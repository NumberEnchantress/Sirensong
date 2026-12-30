//! Sample data for screenshots and headless rendering tests.
//!
//! Nothing here talks to Spotify: the backend is switched offline, the
//! session is marked connected, and every page is filled with plausible
//! content. Cover art comes from a public placeholder service so the artwork
//! pipeline (download, disk cache, accent colour) is exercised too.

use std::time::Instant;

use jiff::{SignedDuration, Timestamp};

use crate::api::models::{
    Album, Artist, ArtistRef, Context, Copyright, Device, Episode, Followers, Image, Owner,
    Page as ApiPage, PlayHistory, PlayableItem, PlaybackState, Playlist, PlaylistItem, Queue,
    ResumePoint, SavedAlbum, SavedEpisode, SavedShow, SavedTrack, SearchResults, Show, Track,
    TrackCount, User,
};
use crate::app::{App, RemoteSnapshot};
use crate::backend::AuthStatus;
use crate::model::*;

fn image(seed: u32) -> Vec<Image> {
    vec![
        Image {
            url: format!("https://picsum.photos/seed/spotifast{seed}/640/640"),
            width: Some(640),
            height: Some(640),
        },
        Image {
            url: format!("https://picsum.photos/seed/spotifast{seed}/300/300"),
            width: Some(300),
            height: Some(300),
        },
        Image {
            url: format!("https://picsum.photos/seed/spotifast{seed}/64/64"),
            width: Some(64),
            height: Some(64),
        },
    ]
}

const ARTISTS: &[&str] = &[
    "Bonobo",
    "Khruangbin",
    "Nils Frahm",
    "Little Simz",
    "Floating Points",
    "Jon Hopkins",
    "Sault",
    "Four Tet",
];

const ALBUMS: &[(&str, usize, &str)] = &[
    ("Fragments", 0, "2022"),
    ("Mordechai", 1, "2020"),
    ("All Melody", 2, "2018"),
    ("Sometimes I Might Be Introvert", 3, "2021"),
    ("Promises", 4, "2021"),
    ("Immunity", 5, "2013"),
    ("Untitled (Black Is)", 6, "2020"),
    ("There Is Love in You", 7, "2010"),
];

const TRACKS: &[&str] = &[
    "Rosewood",
    "Otomo",
    "Shadows",
    "Tides",
    "Elysian",
    "Closer",
    "Counterpart",
    "Sapien",
    "From You",
    "Day by Day",
    "Age of Phase",
    "Polyghost",
    "Time Moves Slow",
    "August 10",
    "So Rare",
    "Fugue",
    "Encores",
    "Sunlight",
    "My Friend the Forest",
    "Kaleidoscope",
];

/// Invented Hebrew and Arabic titles for `--demo-show rtl`: whole lines,
/// lines mixed with English, numbers, brackets, and punctuation.
#[cfg(feature = "demo")]
const RTL_TRACKS: &[(&str, &str, &str)] = &[
    ("שיר ישן (גרסה חיה)", "להקת הים", "גלים, 2024"),
    ("Song 12 שיר ישן, part 3", "Kasia & נועה", "Sessions: חלק ב"),
    ("غيوم في السماء (Live) 2024", "فرقة الغيوم", "السماء"),
    ("ليل طويل، الجزء الأول", "نور", "رحلة 7"),
    ("Tel Aviv Nights: לילות, חלק 2", "Sam & דנה", "Nights"),
    ("مدينة [Remix]", "فرقة الغيوم", "Remixes: مدينة"),
];

fn demo_added_at(index: usize, now: Timestamp) -> String {
    let age = match index {
        0 => SignedDuration::from_secs(30),
        1 => SignedDuration::from_mins(5),
        2 => SignedDuration::from_hours(3),
        3 => SignedDuration::from_hours(2 * 24),
        4 => SignedDuration::from_hours(2 * 7 * 24),
        _ => SignedDuration::from_hours((35 + index as i64) * 24),
    };
    (now - age).to_string()
}

const PLAYLISTS: &[&str] = &[
    "Discover Weekly",
    "Late night focus",
    "Sunday morning",
    "Running 2026",
    "Release Radar",
    "Berlin nights",
    "Dinner party",
    "Deep work",
    "Road trip",
    "Kitchen jams",
];

const TOP_MIXES: &[(&str, &str)] = &[
    ("Downtempo Mix", "Bonobo, Khruangbin and Floating Points"),
    ("Nils Frahm Mix", "Nils Frahm, Jon Hopkins and Four Tet"),
    ("Electronic Mix", "Four Tet, Floating Points and Bonobo"),
    ("Chill Mix", "Khruangbin, Sault and Nils Frahm"),
    ("Hip Hop Mix", "Little Simz, Sault and Khruangbin"),
    ("2010s Mix", "Jon Hopkins, Bonobo and Four Tet"),
];

fn artist_ref(index: usize) -> ArtistRef {
    ArtistRef {
        id: Some(format!("art{index}")),
        name: ARTISTS[index % ARTISTS.len()].to_string(),
        uri: Some(format!("spotify:artist:art{index}")),
    }
}

fn artist(index: usize) -> Artist {
    Artist {
        id: format!("art{index}"),
        name: ARTISTS[index % ARTISTS.len()].to_string(),
        uri: format!("spotify:artist:art{index}"),
        images: image(100 + index as u32),
        genres: vec!["electronic".into(), "downtempo".into(), "ambient".into()],
        followers: Some(Followers {
            total: 1_284_930 + index as u64 * 10_431,
        }),
        popularity: Some(70),
        ..Artist::default()
    }
}

fn album(index: usize) -> Album {
    let (name, artist_index, year) = ALBUMS[index % ALBUMS.len()];
    Album {
        id: format!("alb{index}"),
        name: name.to_string(),
        uri: format!("spotify:album:alb{index}"),
        album_type: Some(if index % 4 == 3 {
            "single".into()
        } else {
            "album".into()
        }),
        total_tracks: Some(12),
        images: image(200 + index as u32),
        artists: vec![artist_ref(artist_index)],
        release_date: Some(match index {
            1 => year.to_string(), // known only to the year
            _ => format!("{year}-03-1{}", index % 9),
        }),
        label: Some("Ninja Tune".into()),
        copyrights: vec![Copyright {
            text: format!("{year} Ninja Tune"),
            kind: "C".into(),
        }],
        ..Album::default()
    }
}

fn track(index: usize) -> Track {
    let album_index = index % ALBUMS.len();
    let mut album = album(album_index);
    album.tracks = None;
    Track {
        id: Some(format!("trk{index}")),
        name: TRACKS[index % TRACKS.len()].to_string(),
        uri: format!("spotify:track:trk{index}"),
        duration_ms: 180_000 + (index as u32 * 37_000) % 240_000,
        explicit: index % 7 == 3,
        artists: vec![artist_ref(album_index)],
        album: Some(album),
        track_number: Some((index % 12) as u32 + 1),
        disc_number: Some(1),
        popularity: Some(60 + (index % 40) as u8),
        ..Track::default()
    }
}

fn playlist(index: usize) -> Playlist {
    let name = PLAYLISTS[index % PLAYLISTS.len()];
    let spotify_owned = matches!(name, "Discover Weekly" | "Release Radar");
    Playlist {
        id: format!("pl{index}"),
        name: name.to_string(),
        uri: format!("spotify:playlist:pl{index}"),
        description: Some(if spotify_owned {
            "Your weekly mixtape of fresh music. Enjoy new music and deep cuts picked for you. Updates every Monday.".into()
        } else {
            String::new()
        }),
        images: image(300 + index as u32),
        owner: Owner {
            id: Some(if spotify_owned {
                "spotify".into()
            } else {
                "demo".into()
            }),
            display_name: Some(if spotify_owned {
                "Spotify".into()
            } else {
                "Carmine".into()
            }),
            uri: None,
        },
        public: Some(index.is_multiple_of(2)),
        collaborative: false,
        snapshot_id: Some("snap".into()),
        tracks: Some(TrackCount {
            total: 30 + index as u32 * 7,
        }),
        followers: Some(Followers {
            total: if spotify_owned {
                1_845_680
            } else {
                12_345 + index as u64
            },
        }),
        ..Playlist::default()
    }
}

fn top_mix(index: usize) -> Playlist {
    let (name, artists) = TOP_MIXES[index % TOP_MIXES.len()];
    Playlist {
        id: format!("mix{index}"),
        name: name.to_string(),
        uri: format!("spotify:playlist:mix{index}"),
        description: Some(artists.to_string()),
        images: image(600 + index as u32),
        owner: Owner {
            id: Some("spotify".into()),
            display_name: Some("Spotify".into()),
            uri: None,
        },
        tracks: Some(TrackCount { total: 50 }),
        ..Playlist::default()
    }
}

fn episode(index: usize, show_index: usize) -> Episode {
    Episode {
        id: format!("ep{show_index}_{index}"),
        name: format!("Episode {}: {}", 120 - index, TRACKS[(index * 3) % TRACKS.len()]),
        uri: format!("spotify:episode:ep{show_index}_{index}"),
        duration_ms: 2_400_000 + (index as u32 * 311_000) % 2_000_000,
        description: "A conversation about how software gets made, why some tools feel fast, and what we can learn from the people who build them. Recorded live.".into(),
        images: image(400 + index as u32),
        release_date: Some(format!("2026-0{}-{:02}", 1 + index % 8, 1 + index % 27)),
        resume_point: Some(ResumePoint {
            fully_played: index.is_multiple_of(5),
            resume_position_ms: if index % 3 == 1 { 600_000 } else { 0 },
        }),
        show: Some(show(show_index)),
        ..Episode::default()
    }
}

fn show(index: usize) -> Show {
    Show {
        id: format!("sh{index}"),
        name: ["Rework", "Song Exploder", "The Rest Is History", "Darknet Diaries"][index % 4].into(),
        uri: format!("spotify:show:sh{index}"),
        publisher: ["37signals", "Hrishikesh Hirway", "Goalhanger", "Jack Rhysider"][index % 4].into(),
        description: "A podcast about a better way to work and run your business. Hosted by the founders of 37signals.".into(),
        images: image(500 + index as u32),
        total_episodes: Some(84),
        ..Show::default()
    }
}

fn page<T>(items: Vec<T>) -> ApiPage<T> {
    let total = items.len() as u32;
    ApiPage {
        items,
        total,
        limit: total,
        offset: 0,
        next: None,
    }
}

#[cfg(feature = "demo")]
const DEMO_LOCAL_FOUND: &str = "spotify:local:Demo+Artist:Home+Recordings:Kitchen+Demo:184";
#[cfg(feature = "demo")]
const DEMO_LOCAL_MISSING: &str = "spotify:local:Demo+Artist:Home+Recordings:Lost+Take:203";

/// Makes the third and fifth rows of `playlist:pl1` local files.
#[cfg(feature = "demo")]
fn demo_local_rows(app: &mut App) {
    let Some(page) = app.playlist_pages.get_mut("pl1") else {
        return;
    };
    for (row, uri, title, ms) in [
        (2, DEMO_LOCAL_FOUND, "Kitchen Demo", 184_000),
        (4, DEMO_LOCAL_MISSING, "Lost Take", 203_000),
    ] {
        if let Some(item) = page.items.items.get_mut(row) {
            item.is_local = true;
            item.item = Some(PlayableItem::Track(Track {
                uri: uri.into(),
                name: title.into(),
                is_local: true,
                duration_ms: ms,
                artists: vec![crate::api::models::ArtistRef {
                    name: "Demo Artist".into(),
                    ..Default::default()
                }],
                album: Some(crate::api::models::Album {
                    name: "Home Recordings".into(),
                    ..Default::default()
                }),
                ..Default::default()
            }));
        }
    }
    page.items.revision = page.items.revision.wrapping_add(1);
}

/// Populates the offline app with cards for screenshots and UI tests.
pub fn populate(app: &mut App) {
    app.soloist_onboarding = crate::settings::SoloistOnboarding::Complete;
    app.backend.set_offline(true);
    // Its recycling bin answers on this computer (round 178).
    app.backend.answer_bin_locally();
    app.offline = true;
    // A demo never reads the real login registration; it shows it off.
    app.autostart = Some(fastframe_autostart::State::Off);
    app.auth = AuthStatus::Connected {
        username: "demo".into(),
    };
    app.local_device_id = Some("local-demo".into());
    app.local_ready = true;
    app.local_playback = crate::backend::LocalPlayback::Ready {
        device_id: "local-demo".into(),
    };
    app.user = Some(User {
        id: "demo".into(),
        display_name: Some("Carmine".into()),
        images: image(1),
        product: Some("premium".into()),
        country: Some("DE".into()),
        uri: Some("spotify:user:demo".into()),
    });

    let playlists: Vec<Playlist> = (0..PLAYLISTS.len()).map(playlist).collect();
    for playlist in &playlists {
        app.saved.insert(playlist.uri.clone(), true);
    }
    app.library.playlists = Loadable::Loaded(playlists.clone());

    let tracks: Vec<Track> = (0..40).map(track).collect();
    for (index, track) in tracks.iter().enumerate() {
        app.saved.insert(track.uri.clone(), index % 3 == 0);
    }

    // Playlist page.
    let mut playlist_page = PlaylistPage {
        playlist: Loadable::Loaded(playlists[1].clone()),
        ..PlaylistPage::default()
    };
    let demo_now = Timestamp::now();
    playlist_page.items.absorb(
        0,
        page(
            tracks
                .iter()
                .enumerate()
                .map(|(index, track)| PlaylistItem {
                    // The first rows deliberately cover each relative-date
                    // unit; the rest remain absolute dates.
                    added_at: Some(demo_added_at(index, demo_now)),
                    is_local: false,
                    // Use multiple contributors so Added By and the byline render.
                    added_by: Some(crate::api::models::UserRef {
                        id: Some(if index % 3 == 1 { "kasia" } else { "sam" }.into()),
                    }),
                    item: Some(PlayableItem::Track(track.clone())),
                    track: None,
                })
                .collect(),
        ),
    );
    playlist_page.contributors.insert("kasia".into());
    playlist_page.contributors.insert("sam".into());
    app.playlist_pages.insert("pl1".into(), playlist_page);
    app.user_names.insert("kasia".into(), Some("Kasia".into()));
    app.user_names.insert("sam".into(), Some("Sam".into()));
    // The playlist owner's picture, as the profile view would answer.
    app.user_images.insert(
        "demo".into(),
        Some(image(1).first().map(|image| image.url.clone()).unwrap()),
    );
    let mut discover_page = PlaylistPage {
        playlist: Loadable::Loaded(playlists[0].clone()),
        ..PlaylistPage::default()
    };
    discover_page.items.absorb(
        0,
        page(
            tracks
                .iter()
                .rev()
                .take(30)
                .map(|track| PlaylistItem {
                    added_at: Some("2026-08-24T05:00:00Z".into()),
                    is_local: false,
                    added_by: None,
                    item: Some(PlayableItem::Track(track.clone())),
                    track: None,
                })
                .collect(),
        ),
    );
    app.playlist_pages.insert("pl0".into(), discover_page);
    // Two songs hidden in Discover Weekly, greyed out and skipped.
    app.hidden_songs.insert(
        playlists[0].uri.clone(),
        tracks
            .iter()
            .rev()
            .skip(2)
            .step_by(5)
            .take(2)
            .map(|track| track.uri.clone())
            .collect(),
    );
    app.hidden_songs_revision += 1;

    // Album page.
    let mut album_page = AlbumPage {
        album: Loadable::Loaded(album(0)),
        ..AlbumPage::default()
    };
    album_page
        .tracks
        .absorb(0, page(tracks.iter().take(12).cloned().collect()));
    app.album_pages.insert("alb0".into(), album_page);
    app.saved.insert("spotify:album:alb0".into(), true);

    // Artist page.
    let mut artist_page = ArtistPage {
        artist: Loadable::Loaded(artist(0)),
        top_tracks: Loadable::Loaded(tracks.iter().take(10).cloned().collect()),
        related: Loadable::Loaded((1..8).map(artist).collect()),
        ..ArtistPage::default()
    };
    let mut albums = PagedList::default();
    albums.absorb(0, page((0..8).map(album).collect()));
    artist_page
        .albums
        .insert(DiscographyFilter::All.groups().to_string(), albums);
    app.artist_pages.insert("art0".into(), artist_page);
    app.saved.insert("spotify:artist:art0".into(), true);

    // Play counts for the album's songs and the artist's popular ones.
    for (index, track) in tracks.iter().take(12).enumerate() {
        let plays = 1_348_772_019 / (index as u64 * 3 + 1) + index as u64 * 7_919;
        app.play_counts.insert(track.uri.clone(), plays);
    }
    for uri in [album(0).uri, artist(0).uri] {
        app.play_count_reads
            .insert(uri, crate::app::PlayCountRead::Answered);
    }

    // Show page.
    let mut show_page = ShowPage {
        show: Loadable::Loaded(show(0)),
        ..ShowPage::default()
    };
    show_page
        .episodes
        .absorb(0, page((0..15).map(|index| episode(index, 0)).collect()));
    app.show_pages.insert("sh0".into(), show_page);

    // Radio pages, for a song and for a playlist. A song radio starts with
    // the song it is based on; a playlist radio has no song seed.
    for (seed, songs) in [
        ("spotify:track:trk0", tracks[..30].to_vec()),
        ("spotify:playlist:pl1", tracks[8..38].to_vec()),
    ] {
        app.radio_pages.insert(
            seed.into(),
            RadioPage {
                songs: Loadable::Loaded(songs),
                ..RadioPage::default()
            },
        );
    }

    // Library.
    app.library.liked.absorb(
        0,
        page(
            tracks
                .iter()
                .filter(|track| app.saved.get(&track.uri) == Some(&true))
                .map(|track| SavedTrack {
                    added_at: Some("2026-06-12T08:30:00Z".into()),
                    track: track.clone(),
                })
                .collect(),
        ),
    );
    app.library.albums.absorb(
        0,
        page(
            (0..8)
                .map(|index| SavedAlbum {
                    added_at: None,
                    album: album(index),
                })
                .collect(),
        ),
    );
    app.library.artists.items = (0..8).map(artist).collect();
    app.library.artists.loaded_once = true;
    app.library.artists.complete = true;
    app.library.shows.absorb(
        0,
        page(
            (0..4)
                .map(|index| SavedShow {
                    added_at: None,
                    show: show(index),
                })
                .collect(),
        ),
    );
    app.library.episodes.absorb(
        0,
        page(
            (0..6)
                .map(|index| SavedEpisode {
                    added_at: None,
                    episode: episode(index, index % 4),
                })
                .collect(),
        ),
    );

    // Home.
    app.home.requested = true;
    app.home.loaded_at = Some(Instant::now());
    // Played from playlists, an album, Liked Songs, and on their own, as
    // Spotify's history reports them, for Home's quick-access tiles.
    let contexts = [
        Some("spotify:playlist:pl1".to_string()),
        Some("spotify:playlist:pl1".to_string()),
        None,
        Some("spotify:album:alb2".to_string()),
        Some("spotify:user:demo:collection".to_string()),
        Some("spotify:playlist:pl4".to_string()),
        None,
        Some("spotify:album:alb0".to_string()),
        Some("spotify:playlist:pl6".to_string()),
    ];
    app.home.recently_played = Loadable::Loaded(
        tracks
            .iter()
            .skip(5)
            .take(12)
            .enumerate()
            .map(|(index, track)| PlayHistory {
                track: track.clone(),
                played_at: Some("2026-08-26T21:12:00Z".into()),
                context: contexts.get(index).cloned().flatten().map(|uri| {
                    crate::api::models::Context {
                        kind: uri.split(':').nth(1).unwrap_or_default().to_string(),
                        uri,
                    }
                }),
                listened_ms: None,
                furthest_ms: None,
            })
            .collect(),
    );
    // Recents tab (queue sidebar) – deduped, timestamped, paginated.
    let recents_now = Timestamp::now();
    app.recents.items = tracks
        .iter()
        .skip(2)
        .take(24)
        .enumerate()
        .map(|(index, track)| PlayHistory {
            track: track.clone(),
            played_at: Some(demo_added_at(index, recents_now)),
            context: None,
            listened_ms: None,
            furthest_ms: None,
        })
        .collect();
    app.recents.loaded_once = true;
    app.recents.loading = false;
    app.recents.error = None;
    // Has more to load (before cursor of oldest item).
    let oldest = recents_now - SignedDuration::from_hours(48);
    // Cursor is unix millis; jiff Timestamp exposes seconds + nanos.
    let millis = oldest.as_second() * 1000 + i64::from(oldest.subsec_nanosecond() / 1_000_000);
    app.recents.after = Some(millis.to_string());
    app.recents.complete = false;
    // Podcast shelf: episodes to continue and new ones, dated from today so
    // the new ones stay new.
    let today = jiff::Zoned::now().date();
    app.home.podcasts = (0..4)
        .map(|show_index| {
            let episodes = (0..3)
                .map(|position| {
                    let mut episode = episode(show_index * 3 + position, show_index);
                    let age = (show_index * 4 + position * 7) as i64;
                    episode.release_date = today
                        .checked_sub(jiff::Span::new().days(age))
                        .ok()
                        .map(|date| date.to_string());
                    let started = match (show_index, position) {
                        (0, 0) => Some(1_200_000),
                        (1, 1) | (3, 1) => Some(900_000),
                        (1, 0) | (2, 0) => Some(0),
                        _ => None,
                    };
                    episode.resume_point = Some(ResumePoint {
                        fully_played: started.is_none(),
                        resume_position_ms: started.unwrap_or(0),
                    });
                    episode.show = None;
                    episode
                })
                .collect();
            (show(show_index), episodes)
        })
        .collect();
    app.home.podcasts_generation = app.home.generation;
    app.home.top_artists = Loadable::Loaded((0..8).map(artist).collect());
    let top_preview: Vec<_> = tracks.iter().skip(10).take(10).cloned().collect();
    let top_all: Vec<_> = tracks.iter().skip(10).cloned().collect();
    app.home.top_tracks = Loadable::Loaded(top_preview.clone());
    app.home.top_tracks_by_period = [
        Loadable::Loaded(top_preview.clone()),
        Loadable::Loaded(top_preview.clone()),
        Loadable::Loaded(top_preview),
    ];
    app.home.top_songs = Loadable::Loaded(top_all.clone());
    app.home.top_songs_by_period = [
        Loadable::Loaded(top_all.clone()),
        Loadable::Loaded(top_all.clone()),
        Loadable::Loaded(top_all),
    ];
    app.home.top_songs_complete = true;
    app.home.top_songs_by_period_complete = [true, true, true];
    app.home.recommendations = Loadable::Loaded(tracks.iter().skip(20).take(10).cloned().collect());
    app.home.made_for_you = Loadable::Loaded(playlists.iter().take(10).cloned().collect());
    app.home.top_mixes = Loadable::Loaded((0..TOP_MIXES.len()).map(top_mix).collect());
    // New releases: this autumn's records, newest first, and their songs.
    let releases: Vec<Album> = (0..8)
        .map(|index| {
            let mut release = album(index);
            release.release_date = Some(format!("2026-10-{:02}", 16 - index * 2));
            release
        })
        .collect();
    app.home.new_release_tracks = Loadable::Loaded(
        releases
            .iter()
            .enumerate()
            .flat_map(|(index, release)| {
                let songs = if release.is_single_release() { 1 } else { 3 };
                (0..songs).map(move |song| {
                    let mut track = track(index + song * ALBUMS.len());
                    track.album = Some(release.clone());
                    track.artists.clone_from(&release.artists);
                    track
                })
            })
            .collect(),
    );
    app.home.new_release_tracks_for = releases.iter().map(|release| release.uri.clone()).collect();
    app.home.new_releases = Loadable::Loaded(releases);

    // Search.
    app.search.query = "Bonobo".into();
    app.search.committed = "Bonobo".into();
    app.search.results = Loadable::Loaded(SearchResults {
        tracks: Some(page(tracks.iter().take(10).cloned().collect())),
        artists: Some(page((0..6).map(artist).collect())),
        albums: Some(page((0..6).map(album).collect())),
        playlists: Some(page(playlists.iter().take(6).cloned().collect())),
        shows: Some(page((0..4).map(show).collect())),
        episodes: Some(page((0..4).map(|index| episode(index, 1)).collect())),
    });
    app.settings.search_history = vec!["Khruangbin".into(), "ambient".into(), "Rework".into()];
    // The demo asks nobody, so on a phone, where friends have a pane of
    // their own, they are there from the start rather than loading for ever.
    #[cfg(all(feature = "demo", target_os = "android"))]
    {
        app.friends = Loadable::Loaded(demo_friends());
    }

    // Playback: a remote speaker is playing the second playlist.
    app.queue = Loadable::Loaded(Queue {
        currently_playing: Some(PlayableItem::Track(tracks[0].clone())),
        queue: tracks
            .iter()
            .skip(1)
            .take(12)
            .cloned()
            .map(PlayableItem::Track)
            .collect(),
    });
    app.devices = vec![
        Device {
            id: Some("local-demo".into()),
            name: "Sirensong".into(),
            is_active: false,
            is_restricted: false,
            volume_percent: Some(70),
            supports_volume: Some(true),
            kind: "computer".into(),
        },
        Device {
            id: Some("remote1".into()),
            name: "Kitchen speaker".into(),
            is_active: true,
            is_restricted: false,
            volume_percent: Some(62),
            supports_volume: Some(true),
            kind: "speaker".into(),
        },
        Device {
            id: Some("remote2".into()),
            name: "Pixel 9".into(),
            is_active: false,
            is_restricted: false,
            volume_percent: Some(40),
            supports_volume: Some(true),
            kind: "smartphone".into(),
        },
    ];
    // Include an unsigned ZeroConf receiver in the device picker.
    app.receivers = vec![crate::zeroconf::Receiver {
        name: "House Spotify".into(),
        device_id: Some("house-speaker".into()),
        address: std::net::IpAddr::V4(std::net::Ipv4Addr::new(192, 168, 1, 42)),
        port: 5555,
        path: "/zc".into(),
        cast: false,
    }];
    app.remote = Some(RemoteSnapshot {
        state: PlaybackState {
            device: Some(app.devices[1].clone()),
            repeat_state: "off".into(),
            shuffle_state: true,
            context: Some(Context {
                uri: playlists[1].uri.clone(),
                kind: "playlist".into(),
            }),
            timestamp: 0,
            progress_ms: Some(83_000),
            is_playing: true,
            item: Some(PlayableItem::Track(tracks[0].clone())),
            currently_playing_type: Some("track".into()),
        },
        received_at: Instant::now(),
    });
    for track in &tracks {
        if let Some(id) = &track.id {
            app.track_cache.insert(id.clone(), track.clone());
        }
    }
}

#[cfg(feature = "demo")]
fn cast_devices(app: &mut App, connecting: bool) {
    app.show_devices = true;
    app.receivers.push(crate::zeroconf::Receiver {
        name: "Living room".into(),
        device_id: Some(crate::cast::device_id("Living room")),
        address: "192.168.1.43".parse().unwrap(),
        port: 8009,
        path: "/".into(),
        cast: true,
    });
    if connecting {
        app.activating_receiver = Some("Living room".into());
    }
}

#[cfg(any(test, feature = "demo"))]
/// Audio outputs as fastframe-audio lists them on Windows: WASAPI endpoint
/// ids, shown by name.
fn demo_outputs() -> Vec<fastframe_audio::DeviceInfo> {
    [
        ("Speakers (Realtek High Definition Audio)", "4d1c"),
        ("VoiceMeeter Input (VB-Audio VoiceMeeter VAIO)", "8a07"),
        (
            "VoiceMeeter Aux Input (VB-Audio VoiceMeeter AUX VAIO)",
            "8a08",
        ),
        ("LG TV (NVIDIA High Definition Audio)", "c3e2"),
    ]
    .into_iter()
    .enumerate()
    .map(|(index, (name, guid))| fastframe_audio::DeviceInfo {
        id: fastframe_audio::DeviceId::new(format!(
            "{{0.0.0.00000000}}.{{{guid}5f3e-9b1a-4c2d-8e7f-00000000000{index}}}"
        )),
        name: name.into(),
        is_default: index == 0,
    })
    .collect()
}

fn sonos_devices(app: &mut App, active: bool) {
    app.show_devices = true;
    app.receivers = vec![crate::zeroconf::Receiver {
        name: "Office".into(),
        device_id: Some("office".into()),
        address: "192.168.1.10".parse().unwrap(),
        port: 1400,
        path: "/spotifyzc".into(),
        cast: false,
    }];
    app.devices
        .retain(|device| device.id.as_deref() != Some("office"));
    if active {
        for device in &mut app.devices {
            device.is_active = false;
        }
        let device = Device {
            id: Some("office".into()),
            name: "Office".into(),
            is_active: true,
            is_restricted: true,
            volume_percent: Some(8),
            supports_volume: Some(true),
            kind: "speaker".into(),
        };
        if let Some(remote) = &mut app.remote {
            remote.state.device = Some(device.clone());
        }
        app.devices.push(device);
    }
}

/// Words to go with the sample track, timed so that the one being sung
/// sits mid-panel at the demo's playback position.
#[cfg(any(test, feature = "demo"))]
fn sample_lyrics() -> crate::lyrics::Lyrics {
    let lines = [
        (40_000, "Streetlights blinking down the river road"),
        (46_500, "Every window holding someone's evening"),
        (53_000, "I keep the radio low so you can sleep"),
        (59_500, "Counting mile markers like a rosary"),
        (66_000, "We left the city with the tank half full"),
        (72_500, "And a map that only shows the way back"),
        (79_000, "But the night is wide and the road is long"),
        (85_500, "And there's nowhere I would rather be"),
        (92_000, "Coffee going cold in the cup holder"),
        (98_500, "Your hand asleep on the gear stick"),
        (105_000, "Somewhere past the county line"),
        (111_500, "The stars come out to see us through"),
        (118_000, "Still the night is wide and the road is long"),
        (124_500, "And there's nowhere I would rather be"),
    ];
    crate::lyrics::Lyrics {
        lines: lines
            .iter()
            .map(|(at_ms, text)| crate::lyrics::Line {
                at_ms: Some(*at_ms),
                text: (*text).to_string(),
                words: Vec::new(),
            })
            .collect(),
        synced: true,
        instrumental: false,
    }
}

/// Invented friends for `--demo-show friends`: one listening now, long
/// titles in two scripts, and each kind of place a song plays from.
#[cfg(feature = "demo")]
fn demo_friends() -> Vec<crate::session_reads::FriendActivity> {
    let now = jiff::Timestamp::now().as_millisecond();
    let friend = |name: &str,
                  minutes: i64,
                  playing: bool,
                  track: &str,
                  artist: &str,
                  context: Option<(&str, &str)>| {
        crate::session_reads::FriendActivity {
            user_uri: format!("spotify:user:{}", name.to_lowercase()),
            user_name: name.into(),
            image_url: None,
            timestamp_ms: now - minutes * 60_000,
            playing,
            track_uri: "spotify:track:4uLU6hMCjMI75M1A2tKUQC".into(),
            track_name: track.into(),
            artist_uri: Some("spotify:artist:0OdUWJ0sBjDrqHygGUXeCF".into()),
            artist_name: artist.into(),
            album_uri: Some("spotify:album:6akEvsycLGftJxYudPjmqK".into()),
            cover_url: None,
            context_uri: context.map(|(uri, _)| uri.to_string()),
            context_name: context.map(|(_, name)| name.to_string()),
        }
    };
    vec![
        friend(
            "Ana",
            0,
            true,
            "Northern Lights",
            "The Glass Harbour",
            Some((
                "spotify:album:6akEvsycLGftJxYudPjmqK",
                "A Thousand Things I Could Tell You",
            )),
        ),
        friend(
            "Marek",
            58,
            false,
            "Legendary Duo",
            "Aleshen",
            Some((
                "spotify:playlist:37i9dQZF1DXcBWIGoYBM5M",
                "Late night drive",
            )),
        ),
        friend(
            "Yuki",
            75,
            false,
            "熱異常 (feat. 宵崎奏&朝比奈まふゆ&東雲絵名&暁山瑞希&KAITO)",
            "25時、ナイトコードで。",
            Some(("spotify:user:yuki:collection", "")),
        ),
        friend(
            "Sam Whitfield-Montgomery",
            1300,
            false,
            "Maneater",
            "Nelly Furtado",
            Some(("spotify:artist:0OdUWJ0sBjDrqHygGUXeCF", "Nelly Furtado")),
        ),
        friend(
            "Lee",
            7200,
            false,
            "Paper Moon Static",
            "Velvetroot Drift",
            Some(("spotify:track:4uLU6hMCjMI75M1A2tKUQC", "Paper Moon Static")),
        ),
    ]
}

/// Applies `--demo-page` and `--demo-show`.
/// Makes the displayed song this computer's playback, with that song's own
/// metadata, so the player bar draws the same as without it.
#[cfg(any(test, feature = "demo"))]
pub(crate) fn play_here(app: &mut App) {
    app.local_ready = true;
    let now = app.now_playing();
    app.local.track = Some(crate::player::LocalTrack {
        uri: now.as_ref().map(|now| now.uri.clone()).unwrap_or_default(),
        title: now
            .as_ref()
            .map(|now| now.title.clone())
            .unwrap_or_default(),
        artists: now
            .as_ref()
            .map(|now| now.artists.clone())
            .unwrap_or_default(),
        album: now
            .as_ref()
            .map(|now| now.album_name.clone())
            .unwrap_or_default(),
        art_url: now.as_ref().and_then(|now| now.art_url.clone()),
        art_small_url: now.as_ref().and_then(|now| now.art_small.clone()),
        duration_ms: now.as_ref().map(|now| now.duration_ms).unwrap_or_default(),
        is_episode: now.as_ref().is_some_and(|now| now.show_id.is_some()),
    });
    app.local.volume = app.settings.volume;
    // Where the displayed song was, so the player bar shows the same time.
    app.local.position_ms = now.as_ref().map_or(0, |now| now.position_ms);
}

/// Half a second of stereo sound shaped like a busy mix, the same every
/// time: a bass line, chords and their overtones at uneven levels up
/// through the mids and highs, a bright hi-hat hiss and pink noise
/// beneath, so a visualizer shows peaks across the whole range rather
/// than a slope from the bass.
#[cfg(feature = "demo")]
pub(crate) fn demo_sound() -> Vec<f64> {
    // Frequency and level of each partial, uneven on purpose so
    // neighbouring bands stand at different heights.
    const PARTIALS: [(f64, f64); 18] = [
        (55.0, 0.16),
        (110.0, 0.07),
        (146.8, 0.1),
        (196.0, 0.04),
        (246.9, 0.09),
        (392.0, 0.03),
        (523.3, 0.08),
        (740.0, 0.025),
        (880.0, 0.07),
        (1174.7, 0.02),
        (1568.0, 0.06),
        (2093.0, 0.018),
        (2637.0, 0.05),
        (3520.0, 0.014),
        (4698.6, 0.04),
        (6271.9, 0.012),
        (8372.0, 0.03),
        (11175.3, 0.01),
    ];
    let rate = f64::from(librespot_playback::SAMPLE_RATE);
    let mut seed = 0x2545_f491_u32;
    let mut white = move || {
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        f64::from(seed) / f64::from(u32::MAX) - 0.5
    };
    // Paul Kellet's economy filter turns white noise pink; the difference
    // of two white samples leaves only the treble, like a hi-hat.
    let (mut b0, mut b1, mut b2, mut last) = (0.0, 0.0, 0.0, 0.0);
    (0..librespot_playback::SAMPLE_RATE as usize / 2)
        .flat_map(|index| {
            let time = index as f64 / rate;
            let noise = white();
            b0 = 0.99765 * b0 + noise * 0.099_046;
            b1 = 0.963 * b1 + noise * 0.296_516_4;
            b2 = 0.57 * b2 + noise * 1.052_691_3;
            let pink = (b0 + b1 + b2 + noise * 0.1848) * 0.12;
            let hiss = (noise - last) * 0.05;
            last = noise;
            let sample = PARTIALS
                .iter()
                .map(|(hertz, level)| {
                    // Everything above the bass half again as loud, so the
                    // skin's bars, four bands each, stand tall too.
                    let level = if *hertz > 100.0 { level * 1.5 } else { *level };
                    level * (time * hertz * std::f64::consts::TAU).sin()
                })
                .sum::<f64>()
                + pink
                + hiss;
            [sample, sample]
        })
        .collect()
}

/// A Client ID of the right shape that Spotify never issued.
#[cfg(feature = "demo")]
const DEMO_CLIENT_ID: &str = "0123456789abcdef0123456789abcdef";

/// Copies a skin into the demo's skins folder and says what it is called
/// there. The demo may be pointed at a skin in someone's real folder, so it
/// writes nothing through a link and never opens the file it would replace:
/// the copy arrives by rename, which replaces a name, not what it points at.
#[cfg(any(feature = "demo", all(test, unix)))]
fn place_skin(source: &std::path::Path, folder: &std::path::Path) -> std::io::Result<String> {
    use std::io::{Error, ErrorKind};
    let name = source
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .ok_or_else(|| Error::new(ErrorKind::InvalidInput, "the skin has no file name"))?;
    // The folder, or the config folder holding it, linked elsewhere would
    // put the writes below in someone's real data.
    for level in folder.ancestors().take(2) {
        if std::fs::symlink_metadata(level).is_ok_and(|meta| meta.file_type().is_symlink()) {
            return Err(Error::new(
                ErrorKind::InvalidInput,
                "the demo's skins folder is a link",
            ));
        }
    }
    std::fs::create_dir_all(folder)?;
    let target = folder.join(&name);
    let source = source.canonicalize()?;
    if target.canonicalize().is_ok_and(|target| target == source) {
        return Ok(name);
    }
    let temporary = folder.join(format!(".{name}.{}.part", std::process::id()));
    let written = std::fs::File::open(&source).and_then(|mut from| {
        let mut to = std::fs::File::create_new(&temporary)?;
        std::io::copy(&mut from, &mut to)?;
        std::fs::rename(&temporary, &target)
    });
    if written.is_err() {
        let _ = std::fs::remove_file(&temporary);
    }
    written.map(|()| name)
}

/// Select sample pages and UI states for deterministic, unauthenticated demos.
/// The By You fixtures cover owned rows and an intentionally unmatched search.
#[cfg(feature = "demo")]
pub fn apply_flags(app: &mut App, page: Option<&str>, show: Option<&str>) {
    // Default screenshots to the main window regardless of saved settings.
    app.settings.winamp_window = false;
    if matches!(page, Some("prerelease" | "prerelease-fog-lake")) {
        let uri = "spotify:prerelease:0kRaNkRxpO16BjxJU0IQAL";
        if let Ok(mut data) =
            crate::prerelease::Prerelease::decode(include_bytes!("testdata/prerelease.pb"), uri)
        {
            let body: serde_json::Value = if page == Some("prerelease-fog-lake") {
                let body: serde_json::Value =
                    serde_json::from_str(include_str!("testdata/fog-lake-prerelease-album.json"))
                        .unwrap();
                let card = crate::prerelease::UpcomingRelease::from_artist(
                    &serde_json::from_str(include_str!("testdata/artist-prerelease.json")).unwrap(),
                )
                .unwrap()
                .unwrap();
                data.uri = card.uri;
                data.release_unix = Some(Timestamp::now().as_second() + 14 * 86400);
                data.album.uri = body["data"]["albumUnion"]["uri"].as_str().unwrap().into();
                data.album.id = data.album.uri.rsplit(':').next().unwrap().into();
                data.album.name = card.name;
                data.album.images = card.images;
                data.album.artists = vec![crate::api::models::ArtistRef {
                    id: Some("04GCjO1r1hPelibCUq9S8H".into()),
                    name: "Fog Lake".into(),
                    uri: Some("spotify:artist:04GCjO1r1hPelibCUq9S8H".into()),
                }];
                body
            } else {
                serde_json::from_str(include_str!("testdata/prerelease-album.json")).unwrap()
            };
            let (tracks, total) = data.album_preview(&body).unwrap();
            if let Some(rows) = body
                .pointer("/data/albumUnion/tracksV2/items")
                .and_then(|rows| rows.as_array())
            {
                for row in rows {
                    if let (Some(uri), Some(count)) = (
                        row.pointer("/track/uri").and_then(|v| v.as_str()),
                        row.pointer("/track/playcount")
                            .and_then(|v| v.as_str())
                            .and_then(|v| v.parse::<u64>().ok()),
                    ) {
                        app.play_counts.insert(uri.into(), count);
                    }
                }
                app.play_count_reads
                    .insert(data.album.uri.clone(), crate::app::PlayCountRead::Answered);
            }
            data.tracks = tracks;
            data.album.total_tracks = Some(total);
            data.saved = Some(false);
            let id = data.album.id.clone();
            app.album_pages.insert(
                id.clone(),
                AlbumPage {
                    album: Loadable::Loaded(data.album.clone()),
                    prerelease: Some(data),
                    ..Default::default()
                },
            );
            app.local_ready = true;
            app.open(Page::Album(id));
        }
    }
    if let Some(page) = page.and_then(Page::decode) {
        app.open(page);
    }
    for surface in show.unwrap_or("").split(',').map(str::trim) {
        match surface {
            "recommendations-denied-before"
            | "recommendations-denied"
            | "recommendations-network"
            | "recommendations-available" => {
                app.open(Page::Home);
                app.settings.home.made_for_you.visible = false;
                app.home.new_releases = Loadable::Loaded(Vec::new());
                app.home.recently_played = Loadable::Loaded(Vec::new());
                app.home.top_artists = Loadable::Loaded(Vec::new());
                app.home.podcasts.clear();
                app.home.top_tracks = Loadable::Loaded((0..3).map(track).collect());
                app.settings.home.recommendations.visible = true;
                if surface == "recommendations-available" {
                    app.home.recommendations = Loadable::Loaded((3..6).map(track).collect());
                } else if surface == "recommendations-denied-before" {
                    // Reference fixture for the old, unhandled HTTP 404 state.
                    app.home.recommendations = Loadable::Failed("Not Found".into());
                } else {
                    app.home.recommendations = Loadable::Loading;
                    let error = if surface == "recommendations-network" {
                        crate::api::ApiError::Network("connection interrupted".into())
                    } else {
                        crate::api::ApiError::Status {
                            status: 404,
                            message: "Not Found".into(),
                        }
                    };
                    app.receive_recommendations(Err(error));
                }
            }
            "artist-upcoming" => {
                app.artist_prereleases.insert(
                    artist(0).uri,
                    crate::prerelease::UpcomingRelease {
                        uri: "spotify:prerelease:08LfxqlFRyEpd5h32mB8ho".into(),
                        name: "A new chapter".into(),
                        images: image(1),
                        release_unix: Timestamp::now().as_second() + 14 * 86400,
                    },
                );
            }
            "spotify-access-missing" | "spotify-access-authorizing" => {
                app.local_ready = false;
                app.local_playback = if surface == "spotify-access-missing" {
                    crate::backend::LocalPlayback::Unavailable
                } else {
                    crate::backend::LocalPlayback::Authorizing
                };
                app.friends = Loadable::Loaded(Vec::new());
            }
            "soloist-audio" => {
                app.soloist_audio = true;
                app.settings.player_bar_vis = crate::settings::PlayerBarVis::Spectrum;
                app.winamp.tap.push(&demo_sound(), 1.0);
            }
            "soloist-welcome" => {
                app.soloist_onboarding = crate::settings::SoloistOnboarding::Welcome;
            }
            "soloist-onboarding" => {
                app.soloist_onboarding = crate::settings::SoloistOnboarding::Setup;
            }
            "soloist-settled" => app.soloist_settled = true,
            "soloist-optional" => app.soloist_setup_optional = true,
            "soloist-home" => app.open(Page::Home),
            // Past the waits that change what a step says.
            "soloist-slow" => {
                let long_ago = std::time::Duration::from_secs(120);
                if let Some(past) = std::time::Instant::now().checked_sub(long_ago) {
                    app.soloist_status_at = past;
                }
            }
            "soloist-setup"
            | "soloist-starting"
            | "soloist-downloading"
            | "soloist-download-unknown"
            | "soloist-pairing"
            | "soloist-ready"
            | "soloist-verifying"
            | "soloist-playing"
            | "soloist-needs-key"
            | "soloist-reconnecting"
            | "soloist-error"
            | "soloist-bad-build" => {
                use crate::soloist::{Failure, Status};
                if surface != "soloist-playing" {
                    app.open(Page::Settings);
                }
                app.settings.soloist_enabled = surface != "soloist-setup";
                app.soloist_settled = surface != "soloist-verifying";
                app.soloist_status = match surface {
                    "soloist-starting" => Status::Starting,
                    "soloist-needs-key" => Status::NeedsKey,
                    "soloist-download-unknown" => Status::Downloading {
                        received: 0,
                        total: 0,
                    },
                    "soloist-reconnecting" => {
                        app.soloist_retry_at =
                            Some(std::time::Instant::now() + std::time::Duration::from_secs(3600));
                        Status::Failed(Failure::Stopped)
                    }
                    "soloist-downloading" => Status::Downloading {
                        received: 8_000_000,
                        total: 14_000_000,
                    },
                    "soloist-pairing" => Status::Pairing {
                        name: "Sirensong Soloist (12345678)".into(),
                        version: "1.3.10".into(),
                    },
                    "soloist-ready" | "soloist-playing" | "soloist-verifying" => {
                        app.soloist_device_id =
                            (surface != "soloist-verifying").then(|| "demo-soloist".into());
                        if surface == "soloist-playing" {
                            let device = Device {
                                id: app.soloist_device_id.clone(),
                                name: "Sirensong Soloist (12345678)".into(),
                                kind: "speaker".into(),
                                is_active: true,
                                volume_percent: Some(62),
                                supports_volume: Some(true),
                                ..Default::default()
                            };
                            for other in &mut app.devices {
                                other.is_active = false;
                            }
                            app.devices.push(device.clone());
                            app.selected_device = device.id.clone();
                            if let Some(remote) = &mut app.remote {
                                remote.state.device = Some(device);
                            }
                        }
                        Status::Ready {
                            name: "Sirensong Soloist (12345678)".into(),
                            version: "1.3.10".into(),
                            expires: crate::soloist::install::now()
                                + 75 * crate::soloist::install::DAY,
                        }
                    }
                    "soloist-error" => Status::Failed(Failure::NotReady),
                    "soloist-bad-build" => Status::Failed(Failure::BadBuild),
                    _ => Status::Off,
                };
            }
            "prerelease-light-artwork" => {
                for page in app.album_pages.values_mut() {
                    if let Some(data) = &mut page.prerelease {
                        data.color = Some([255, 255, 255]);
                    }
                }
            }
            "presaved" => {
                for page in app.album_pages.values_mut() {
                    if let Some(data) = &mut page.prerelease {
                        data.saved = Some(true);
                    }
                }
            }
            "library-list"
            | "library-list-narrow"
            | "library-list-wide"
            | "library-grid"
            | "library-grid-narrow"
            | "library-grid-wide" => {
                app.settings.sidebar_grid = surface.starts_with("library-grid");
                app.settings.art_expanded = false;
                app.settings.sidebar_width = if surface.ends_with("-narrow") {
                    230.0
                } else if surface.ends_with("-wide") {
                    600.0
                } else {
                    380.0
                };
            }
            "library-by-you" => app.settings.library_by_you = true,
            // Home as the map of the playlists.
            "playlist-map" => app.settings.home.playlist_map = true,
            // The map's folder colours ending with their folders, and the
            // box behind what is in no folder.
            "map-fit" => app.settings.home.map_folder_fit = true,
            "map-loose-box" => app.settings.home.map_loose_box = true,
            // A large library, for the map: hundreds of playlists in nested
            // folders, many of them followed, with every kind listed and By
            // You on.
            "big-library" => {
                use crate::player::RootlistEntry;
                app.settings.home.playlist_map = true;
                app.settings.library_kinds = Vec::new();
                app.settings.library_by_you = true;
                let playlists: Vec<Playlist> = (0..320).map(playlist).collect();
                let mut rootlist = Vec::new();
                let mut next = 0;
                let mut take = |rootlist: &mut Vec<RootlistEntry>, count: usize| {
                    for _ in 0..count {
                        rootlist.push(RootlistEntry::Playlist(format!(
                            "spotify:playlist:pl{next}"
                        )));
                        next += 1;
                    }
                };
                for folder in 0..9 {
                    rootlist.push(RootlistEntry::FolderStart {
                        id: format!("big{folder}"),
                        name: format!("Folder {}", folder + 1),
                    });
                    take(&mut rootlist, 12 + folder * 3);
                    if folder % 3 == 0 {
                        rootlist.push(RootlistEntry::FolderStart {
                            id: format!("big{folder}-inner"),
                            name: format!("Inside {}", folder + 1),
                        });
                        take(&mut rootlist, 10);
                        rootlist.push(RootlistEntry::FolderEnd);
                    }
                    rootlist.push(RootlistEntry::FolderEnd);
                }
                take(&mut rootlist, 60);
                app.rootlist = rootlist;
                app.library.playlists = Loadable::Loaded(playlists);
            }
            // `playlist:pl5` holding 10,000 songs, each named "Huge row N",
            // for timing a very long list.
            "huge-playlist" => {
                let mut huge = playlist(5);
                huge.tracks = Some(TrackCount { total: 10_000 });
                let mut huge_page = PlaylistPage {
                    playlist: Loadable::Loaded(huge),
                    ..PlaylistPage::default()
                };
                // `page` here is this function's argument; the module's
                // helper is named in full.
                huge_page.items.absorb(
                    0,
                    self::page(
                        (0..10_000)
                            .map(|index| PlaylistItem {
                                added_at: Some("2026-08-24T05:00:00Z".into()),
                                is_local: false,
                                added_by: None,
                                item: Some(PlayableItem::Track(Track {
                                    name: format!("Huge row {index}"),
                                    ..track(index)
                                })),
                                track: None,
                            })
                            .collect(),
                    ),
                );
                app.playlist_pages.insert("pl5".into(), huge_page);
            }
            // Folders of 100 and 200 playlists among shorter ones.
            "long-folders" => {
                use crate::player::RootlistEntry;
                app.settings.home.playlist_map = true;
                app.settings.library_kinds = Vec::new();
                app.settings.library_by_you = true;
                let sizes = [100, 12, 200, 6, 35, 20, 60];
                let whole = sizes.iter().sum::<usize>() + 25;
                let mut next = (0..whole)
                    .map(|index| RootlistEntry::Playlist(format!("spotify:playlist:pl{index}")));
                let mut rootlist = Vec::new();
                for (folder, size) in sizes.into_iter().enumerate() {
                    rootlist.push(RootlistEntry::FolderStart {
                        id: format!("long{folder}"),
                        name: format!("Folder of {size}"),
                    });
                    rootlist.extend(next.by_ref().take(size));
                    rootlist.push(RootlistEntry::FolderEnd);
                }
                rootlist.extend(next);
                app.rootlist = rootlist;
                app.library.playlists = Loadable::Loaded((0..whole).map(playlist).collect());
            }
            "sidebar-map" => app.settings.sidebar_map = true,
            // A playlist in the Library's pane, beside the page.
            "library-page" => app
                .actions
                .push(Action::OpenInLibraryPane(Page::Playlist("pl1".into()))),
            // The search log, with a few searches kept, open from Home's
            // button; `search-log-open` shows the first search's results.
            "search-log" | "search-log-open" => {
                use crate::search_log::{Entry, Found};
                app.settings.search_log = true;
                app.settings.search_log_button = true;
                let path = app.dirs.search_log_file();
                let found = |kind: &str, uri: &str, name: &str, by: &str| Found {
                    kind: kind.into(),
                    uri: uri.into(),
                    name: name.into(),
                    by: by.into(),
                };
                for (index, (query, results)) in [
                    (
                        "khruangbin",
                        vec![
                            found("song", "spotify:track:t2", "Otomo", "Khruangbin"),
                            found("artist", "spotify:artist:art0", "Khruangbin", ""),
                            found("album", "spotify:album:al2", "Mordechai", "Khruangbin"),
                        ],
                    ),
                    (
                        "late night",
                        vec![found(
                            "playlist",
                            "spotify:playlist:pl1",
                            "Late night focus",
                            "",
                        )],
                    ),
                    (
                        "bonobo",
                        vec![found("song", "spotify:track:t1", "Rosewood", "Bonobo")],
                    ),
                ]
                .into_iter()
                .rev()
                .enumerate()
                {
                    app.search_log.record(
                        &path,
                        Entry {
                            at: format!("2026-11-12T1{index}:30:00Z"),
                            query: query.into(),
                            results,
                        },
                        None,
                    );
                }
                app.dialog = Some(crate::model::Dialog::SearchLog {
                    open: (surface == "search-log-open").then_some(0),
                    clearing: false,
                });
            }
            // The guessing game, its playing song being guessed.
            "game-typed" | "game-grid" | "game-colour" | "game-honor" => {
                let mode = match surface {
                    "game-typed" => crate::game::Mode::Typed,
                    "game-grid" => crate::game::Mode::CoverGrid,
                    "game-colour" => crate::game::Mode::MainColour,
                    _ => crate::game::Mode::Honor,
                };
                let mut songs: Vec<crate::api::models::Track> = app
                    .playlist_pages
                    .values()
                    .flat_map(|page| page.items.items.iter())
                    .filter_map(|item| match item.playable() {
                        Some(PlayableItem::Track(track)) => Some(track.clone()),
                        _ => None,
                    })
                    .collect();
                if let Some(PlayableItem::Track(track)) = app.now_playing_item() {
                    songs.insert(0, track);
                }
                app.game = Some(crate::game::Session {
                    setup: crate::game::Setup {
                        mode,
                        hiding: crate::game::Hiding::Blanked,
                        grid: 9,
                    },
                    source: crate::game::LIBRARY.into(),
                    songs,
                    played: 3,
                    points: 17,
                    ..Default::default()
                });
                app.open(Page::Game);
            }
            // Vacuum on, with pictures drawn offline.
            "vacuum" => {
                app.settings.vacuum.on = true;
                app.settings.vacuum.pictures = crate::vacuum::gate::Pictures::Generated;
            }
            // The map sized by listening, over a few weeks of plays.
            "map-listening" => {
                app.settings.home.map_listening = true;
                let hours = [
                    ("pl1", 14.0),
                    ("pl2", 3.5),
                    ("pl3", 1.0),
                    ("pl4", 8.0),
                    ("pl5", 0.4),
                ];
                for (index, (id, hours)) in hours.into_iter().enumerate() {
                    app.plays.record(
                        crate::api::models::Track {
                            uri: format!("spotify:track:demo-heard-{index}"),
                            ..Default::default()
                        },
                        jiff::Timestamp::now(),
                        Some(&format!("spotify:playlist:{id}")),
                        std::time::Duration::from_secs_f64(hours * 3600.0),
                        0,
                    );
                }
            }
            "show-version" => {
                app.demo_windows_controls = true;
                app.settings.custom_titlebar = true;
                app.settings.show_version = true;
            }
            "map-folder" => {
                app.settings.home.playlist_map = true;
                app.library_folder = Some("f1".into());
            }
            "map-circles" => {
                app.settings.home.playlist_map = true;
                app.settings.home.map_layout = crate::settings::MapLayout::Circles;
            }
            // The colour editor open, starting from the colours in use.
            "theme-editor" => app.theme_draft = Some(app.palette),
            // This fork's Terminal theme in use.
            "terminal" | "incarnadine" => {
                let (filename, text) =
                    crate::theme::FORK_THEMES[usize::from(surface == "incarnadine")];
                if let Ok(palette) = fastframe_theme::parse_palette(text) {
                    app.settings.custom_theme = Some(filename.into());
                    app.settings.custom_theme_cache = Some(crate::theme::CustomTheme {
                        filename: filename.into(),
                        palette,
                    });
                }
            }
            // Several kinds ticked list as one mixed list, by name.
            "library-mixed" => {
                app.settings.library_group_kinds = false;
                app.settings.library_mixed_sort = Some(crate::settings::LibrarySort::Name);
            }
            "library-by-you-empty" => {
                app.settings.library_by_you = true;
                app.library.filter = "No matching playlist".into();
            }
            "queue" => app.show_queue_panel = true,
            "friends" => {
                app.show_friends_panel = true;
                app.friends = Loadable::Loaded(demo_friends());
            }
            "playing-next" => {
                app.show_queue_panel = true;
                if let Loadable::Loaded(queue) = &app.queue {
                    app.manual_queue = queue
                        .queue
                        .iter()
                        .take(6)
                        .map(|item| item.uri().to_string())
                        .collect();
                }
                // Local playback is the only target that can be reordered
                // or inserted into positionally; simulate it active so the
                // drag-to-reorder behaviour is reviewable here. Carry over
                // the displayed track's own metadata rather than a bare
                // default, so the player bar and top bar render the same
                // as without this override.
                play_here(app);
                app.local.playback = crate::player::Playback::Paused;
            }
            "player-bar-spectrum" | "player-bar-waveform" | "player-bar-both" => {
                app.settings.player_bar_vis = match surface {
                    "player-bar-spectrum" => crate::settings::PlayerBarVis::Spectrum,
                    "player-bar-waveform" => crate::settings::PlayerBarVis::Waveform,
                    _ => crate::settings::PlayerBarVis::Both,
                };
                play_here(app);
                app.local.playback = crate::player::Playback::Playing;
                app.winamp.tap.push(&demo_sound(), 1.0);
                // Read the cover's colours, as a change of song does, so the
                // visualizer draws in them.
                if let Some(now) = app.now_playing() {
                    app.tint_for(now.art_small.or(now.art_url).as_deref());
                }
            }
            // The sign-in card and the card while the session connects.
            "signed-out" => {
                app.auth = AuthStatus::SignedOut;
                app.user = None;
            }
            "connecting" => {
                app.auth = AuthStatus::Connecting;
                app.user = None;
            }
            // The sign-in card for someone signing in again with their app,
            // and each way Spotify can turn a sign-in down.
            "sign-in-returning" => {
                app.auth = AuthStatus::SignedOut;
                app.user = None;
                app.settings.web_client_id = Some(DEMO_CLIENT_ID.into());
            }
            "sign-in-malformed" => {
                app.auth = AuthStatus::SignedOut;
                app.user = None;
                app.settings.web_client_id = Some("developer.spotify.com/dashboard".into());
            }
            "sign-in-shared-retired" | "sign-in-unknown-client" | "sign-in-not-allowed" => {
                use crate::backend::SignInProblem;
                app.auth = AuthStatus::Refused(match surface {
                    "sign-in-shared-retired" => SignInProblem::SharedRetired,
                    "sign-in-unknown-client" => SignInProblem::UnknownClient,
                    _ => SignInProblem::AccountNotAllowed,
                });
                app.user = None;
                if surface != "sign-in-shared-retired" {
                    app.settings.web_client_id = Some(DEMO_CLIENT_ID.into());
                }
            }
            // Settings for a listener still on the shared grant from before
            // 0.14.2, and for one using their own app.
            "shared-grant" => app.shared_grant = true,
            "own-app" => {
                app.settings.web_client_id = Some(DEMO_CLIENT_ID.into());
                app.web_app = Some(DEMO_CLIENT_ID.into());
            }
            "waiting-for-browser" => {
                app.auth = AuthStatus::WaitingForBrowser {
                    url: "https://accounts.spotify.com/authorize".into(),
                };
                app.user = None;
            }
            "recents" => {
                app.show_queue_panel = true;
                app.queue_tab = QueueTab::Recents;
            }
            // Deterministic panel states for translation and layout reviews.
            "queue-empty" | "queue-loading" | "queue-error" => {
                app.show_queue_panel = true;
                app.queue = match surface {
                    "queue-loading" => Loadable::Loading,
                    "queue-error" => Loadable::Failed("Connection interrupted".into()),
                    _ => Loadable::Loaded(Queue::default()),
                };
            }
            "recents-empty" | "recents-loading" | "recents-error" => {
                app.show_queue_panel = true;
                app.queue_tab = QueueTab::Recents;
                app.recents.items.clear();
                app.recents_view = std::sync::Arc::from([]);
                app.recents.complete = true;
                app.recents.loaded_once = true;
                app.recents.loading = surface == "recents-loading";
                app.recents.error =
                    (surface == "recents-error").then(|| "Connection interrupted".into());
            }
            "collection-loading" => match app.page().clone() {
                Page::Playlist(id) => {
                    app.playlist_pages.get_mut(&id).unwrap().playlist = Loadable::Loading
                }
                Page::Album(id) => app.album_pages.get_mut(&id).unwrap().album = Loadable::Loading,
                Page::Artist(id) => {
                    app.artist_pages.get_mut(&id).unwrap().artist = Loadable::Loading
                }
                Page::Show(id) => app.show_pages.get_mut(&id).unwrap().show = Loadable::Loading,
                _ => {}
            },
            "lyrics-follow"
            | "lyrics-empty"
            | "lyrics-loading"
            | "lyrics-error"
            | "lyrics-instrumental"
            | "lyrics-no-playback" => {
                app.show_lyrics_panel = true;
                app.lyrics_uri = app.now_playing().map(|now| now.uri);
                app.lyrics_following = false;
                app.lyrics = match surface {
                    "lyrics-empty" => Loadable::Loaded(None),
                    "lyrics-loading" => Loadable::Loading,
                    "lyrics-error" => Loadable::Failed("Connection interrupted".into()),
                    _ => {
                        let mut lyrics = sample_lyrics();
                        lyrics.instrumental = surface == "lyrics-instrumental";
                        Loadable::Loaded(Some(lyrics))
                    }
                };
                if surface == "lyrics-no-playback" {
                    app.remote = None;
                }
            }
            "devices" => app.show_devices = true,
            // Home while Spotify has yet to answer for its shelves.
            "home-loading" => {
                app.home.recently_played = Loadable::Loading;
                app.home.top_artists = Loadable::Loading;
                app.home.made_for_you = Loadable::Loading;
                app.home.top_mixes = Loadable::NotLoaded;
            }
            // The device picker's audio outputs, as fastframe-audio lists
            // them on Windows.
            "audio-outputs" => {
                app.show_devices = true;
                app.output_devices = Loadable::Loaded(demo_outputs());
            }
            "sonos-idle" => sonos_devices(app, false),
            "sonos-active" => sonos_devices(app, true),
            // The phone plays instead of the speaker, for captures of how
            // remote playback names and draws the playing device.
            "phone-playing" => {
                for device in &mut app.devices {
                    device.is_active = device.kind == "smartphone";
                }
                if let Some(remote) = &mut app.remote {
                    remote.state.device =
                        app.devices.iter().find(|device| device.is_active).cloned();
                }
            }
            "cast-idle" => cast_devices(app, false),
            "cast-connecting" => cast_devices(app, true),
            // These paired states capture both outcomes of the collection
            // Shuffle click for the PR visual comparison.
            "shuffle-selected" => {
                app.apply(Action::SetShuffle(true), &egui::Context::default());
            }
            "shuffle-started" => {
                app.apply(
                    Action::ShufflePlay("spotify:playlist:pl0".into()),
                    &egui::Context::default(),
                );
            }
            // Two local files in `playlist:pl1`, its third and fifth rows,
            // and no local files folder: both are unavailable.
            "local-rows" => demo_local_rows(app),
            // The same rows, and a local files folder of 128 songs that holds
            // the third row's file but not the fifth's.
            "local-files" => {
                demo_local_rows(app);
                app.settings.local_files_folder = Some("/home/you/Music".into());
                let mut uris: std::collections::HashMap<String, std::path::PathBuf> = (0..127)
                    .map(|n| {
                        (
                            format!("spotify:local:Demo:Demo:Song+{n}:180"),
                            format!("/home/you/Music/Song {n}.mp3").into(),
                        )
                    })
                    .collect();
                uris.insert(
                    crate::app::local_file_key(DEMO_LOCAL_FOUND),
                    "/home/you/Music/Kitchen Demo.mp3".into(),
                );
                app.local_files = Some((vec!["/home/you/Music".into()], std::sync::Arc::new(uris)));
            }
            "rtl" => {
                if let Some(page) = app.playlist_pages.get_mut("pl1") {
                    for (item, &(title, artist, album)) in
                        page.items.items.iter_mut().zip(RTL_TRACKS)
                    {
                        if let Some(PlayableItem::Track(track)) = &mut item.item {
                            track.name = title.into();
                            if let Some(first) = track.artists.first_mut() {
                                first.name = artist.into();
                            }
                            if let Some(album_ref) = &mut track.album {
                                album_ref.name = album.into();
                            }
                        }
                    }
                    page.items.revision += 1;
                }
            }
            "german" => {
                app.settings.language =
                    crate::settings::LanguageChoice::Locale(crate::i18n::Locale::German);
                app.locale = crate::i18n::Locale::German;
            }
            "update" => {
                app.update = Some(crate::updates::Release {
                    version: "0.7.1".into(),
                    url: "https://spotifast.rocks/download/".into(),
                    published_at: None,
                });
            }
            // The update window with a download ready to install.
            "update-ready" => {
                let installation = crate::updates::Installation {
                    executable: "/opt/spotifast/spotifast".into(),
                    kind: crate::updates::Kind::Portable,
                };
                app.update = Some(crate::updates::Release {
                    version: "0.18.0".into(),
                    url: "https://github.com/crmne/spotifast/releases/tag/v0.18.0".into(),
                    published_at: None,
                });
                app.update_support = Some(Ok(installation.clone()));
                app.update_download = crate::updates::DownloadState::Ready(Box::new(
                    crate::updates::Prepared::sample(installation, "0.18.0"),
                ));
                app.show_update = true;
            }
            // Settings filtered down to when updates install.
            "settings-updates" => {
                app.winamp.demo_settings_filter = Some("Install updates".into());
            }
            // The update window of a copy that can't update itself, for
            // each way Spotifast is installed.
            "update-aur" | "update-homebrew" | "update-copr" | "update-nixos" | "update-deb"
            | "update-rpm" | "update-flatpak" | "update-appimage" => {
                use crate::updates::{Manager, Notice, Route};
                let version = "0.18.0";
                let file = |name: &str| {
                    format!(
                        "https://github.com/crmne/spotifast/releases/download/v{version}/{name}"
                    )
                };
                let managed = |manager, command: Option<&str>| Route::Managed {
                    manager,
                    command: command.map(str::to_owned),
                };
                let route = match surface {
                    "update-aur" => Some(managed(Manager::Aur, Some("yay -Syu spotifast-bin"))),
                    "update-homebrew" => Some(managed(
                        Manager::HomebrewCask,
                        Some("brew upgrade --cask spotifast"),
                    )),
                    "update-copr" => Some(Route::Copr {
                        command: Some("sudo dnf upgrade --refresh spotifast".into()),
                    }),
                    "update-nixos" => Some(managed(Manager::Nix, None)),
                    "update-deb" => Some(Route::Deb {
                        download: file("spotifast_0.18.0_amd64.deb"),
                        command: "sudo apt install ~/Downloads/spotifast_0.18.0_amd64.deb".into(),
                    }),
                    "update-rpm" => Some(Route::Rpm {
                        command: format!(
                            "sudo dnf install {}",
                            file("spotifast-0.18.0-1.x86_64.rpm")
                        ),
                    }),
                    "update-flatpak" => Some(Route::FlatpakBundle {
                        download: file("spotifast-v0.18.0-x86_64.flatpak"),
                        command:
                            "flatpak install --user ~/Downloads/spotifast-v0.18.0-x86_64.flatpak"
                                .into(),
                    }),
                    _ => None,
                };
                let reason = if route.is_none() {
                    crate::updates::Unsupported::NotWritable
                } else {
                    crate::updates::Unsupported::NotPortable
                };
                app.update = Some(crate::updates::Release {
                    version: version.into(),
                    url: format!("https://github.com/crmne/spotifast/releases/tag/v{version}"),
                    published_at: None,
                });
                app.update_support = Some(Err(Notice {
                    reason: reason.to_string(),
                    route,
                }));
                app.show_update = true;
            }
            "personal-app" => app.dialog = Some(Dialog::PersonalAppIntro),
            "slow-banner" => app.slow_banner = true,
            "audio-key-banner" => app.audio_key_banner = true,
            "many-devices" => {
                app.show_devices = true;
                app.devices.extend((0..40).map(|index| Device {
                    id: Some(format!("speaker-{index}")),
                    name: format!("Speaker {index:02}"),
                    kind: "speaker".into(),
                    ..Default::default()
                }));
            }
            "shortcuts" => app.dialog = Some(Dialog::Shortcuts),
            "premium" => app.dialog = Some(Dialog::PremiumNeeded),
            "edit" => {
                app.dialog = Some(Dialog::EditPlaylist {
                    id: "pl1".into(),
                    name: "Long Way Home".into(),
                    description: "Songs for the road".into(),
                    public: Some(false),
                    cover: Default::default(),
                });
            }
            "create" => {
                app.dialog = Some(Dialog::CreatePlaylist {
                    name: "Autumn drives".into(),
                    public: false,
                    add_uris: vec!["spotify:track:trk1".into()],
                    into: None,
                })
            }
            "duplicate" => {
                app.dialog = Some(Dialog::ConfirmPlaylistDuplicates {
                    position: None,
                    playlist_id: "pl1".into(),
                    playlist_name: "Long Way Home".into(),
                    items: vec![PlayableItem::Track(track(1))],
                    duplicate_uris: vec!["spotify:track:trk1".into()],
                })
            }
            // A Spotify mix whose songs carry only the epoch Spotify stamps on
            // dates it never recorded.
            "undated-mix" => {
                if let Some(page) = app.playlist_pages.get_mut("pl0") {
                    for item in &mut page.items.items {
                        item.added_at = Some("1970-01-01T00:00:00Z".into());
                    }
                }
            }
            "light" => {
                app.settings.theme = crate::settings::ThemeChoice::Light;
                app.actions.push(Action::SettingsChanged);
            }
            "dark" => {
                app.settings.theme = crate::settings::ThemeChoice::Dark;
                app.actions.push(Action::SettingsChanged);
            }
            // Settings filtered down to the skin cards.
            "settings-skins" => {
                app.winamp.demo_settings_filter = Some("Mini player".into());
            }
            "settings-player-skins" => {
                app.winamp.demo_settings_filter = Some("Windows Media Player".into());
            }
            // Follow system on a desktop fixed light or dark (Linux), for
            // shots of the light and dark mode themes.
            "system-light" | "system-dark" => {
                app.settings.theme = crate::settings::ThemeChoice::System;
                app.settings.custom_theme = None;
                #[cfg(target_os = "linux")]
                {
                    app.system_appearance = Some(crate::appearance::SystemAppearance::fixed(
                        surface == "system-dark",
                    ));
                }
                app.actions.push(Action::SettingsChanged);
            }
            "song-top-result" => {
                if let Loadable::Loaded(results) = &mut app.search.results {
                    results.artists = None;
                }
            }
            "finite-playlist" => {
                if let Some(page) = app.playlist_pages.get_mut("pl1") {
                    let seed = page.items.items.clone();
                    page.items.items = seed.iter().cycle().take(50).cloned().collect();
                    page.items.total = Some(1000);
                    page.items.next_offset = Some(50);
                    page.items.revision += 1;
                    if let Some(playlist) = page.playlist.get_mut() {
                        playlist.tracks = Some(crate::api::models::TrackCount { total: 1000 });
                    }
                }
            }
            "focus" => app.settings.sidebar_visible = false,
            // A cold start: no device is playing anything, and all the app
            // has is the song the last session ended on.
            "resume" => {
                app.remote = None;
                app.resume_context = Some("spotify:playlist:pl1".into());
                app.resume_track = Some("spotify:track:trk0".into());
                app.resume_position_ms = 19_566;
            }
            // The same cold start, one press of Next in: the song moved on
            // and nothing started playing.
            "resume-next" => {
                app.remote = None;
                app.resume_context = Some("spotify:playlist:pl1".into());
                app.resume_track = Some("spotify:track:trk0".into());
                app.resume_position_ms = 19_566;
                app.actions.push(Action::Next);
            }
            // Use the built-in skin for deterministic screenshots.
            "winamp" | "winamp-bars" | "winamp-scope" | "winamp-turkish" => {
                app.settings.winamp_window = true;
                app.settings.skin = None;
                // Two screen pixels per skin pixel, whatever the display, so
                // captures match the pages that show them.
                app.settings.skin_scale = Some(2);
                if surface == "winamp-turkish"
                    && let Some(remote) = &mut app.remote
                    && let Some(PlayableItem::Track(track)) = &mut remote.state.item
                {
                    // A dotless i must keep the skin font for the whole title.
                    track.name = "Tokyo Manifesto".into();
                    track.duration_ms = 265_000;
                    track.artists[0].name = "Cihangir Eryıldız".into();
                }
                if matches!(surface, "winamp-bars" | "winamp-scope") {
                    app.settings.vis = if surface == "winamp-bars" {
                        crate::settings::VisMode::Bars
                    } else {
                        crate::settings::VisMode::Scope
                    };
                    play_here(app);
                    app.local.playback = crate::player::Playback::Playing;
                    app.winamp.tap.push(&demo_sound(), 1.0);
                }
            }
            surface if surface.starts_with("wmp-run=") => {
                // `|` stands for the comma that separates surfaces.
                let script = surface["wmp-run=".len()..].replace('|', ",");
                app.winamp.demo_scripts.push(script);
            }
            surface if surface.starts_with("wmp-skin=") => {
                // Through the skins folder, as the real load path reads it.
                let path = std::path::Path::new(&surface["wmp-skin=".len()..]);
                let placed = place_skin(path, &app.dirs.skins_dir());
                if let Err(error) = &placed {
                    log::warn!("the demo left {} alone: {error}", path.display());
                }
                if let Ok(name) = placed {
                    app.settings.winamp_window = true;
                    app.settings.skin = Some(name);
                    app.settings.skin_scale = Some(1);
                    app.settings.vis = crate::settings::VisMode::Bars;
                    play_here(app);
                    app.local.playback = crate::player::Playback::Playing;
                    app.winamp.tap.push(&demo_sound(), 1.0);
                    app.winamp.demo_sounding = true;
                }
            }
            // MilkDrop with something to answer, beside a skin: give it
            // after the skin, whose window the Winamp frame then opens from.
            "milkdrop-framed" => {
                app.settings.milkdrop_open = true;
                app.settings.skin_scale = Some(2);
                app.winamp.demo_sounding = true;
            }
            // Full screen lyrics with MilkDrop behind them, on whatever is
            // in the demo's presets folder.
            "lyrics-immersive" => {
                app.demo_lyrics_milkdrop(true);
                app.lyrics = Loadable::Loaded(Some(sample_lyrics()));
                app.winamp.demo_sounding = true;
                play_here(app);
                app.local.playback = crate::player::Playback::Playing;
                app.actions.push(crate::model::Action::EnterImmersive);
            }
            "lyrics-milkdrop" | "lyrics-art" => {
                app.demo_lyrics_milkdrop(surface == "lyrics-milkdrop");
                app.lyrics = Loadable::Loaded(Some(sample_lyrics()));
                app.winamp.demo_sounding = true;
                play_here(app);
                app.local.playback = crate::player::Playback::Playing;
            }
            "playlist" => app.settings.playlist_open = true,
            "shade" => app.settings.winamp_shaded = true,
            "playlist-shade" => app.settings.playlist_shaded = true,
            "eq" => {
                app.settings.eq_open = true;
                app.settings.eq_on = true;
                app.settings.eq_bands_db = crate::eq::PRESETS[13].bands_db;
            }
            "presets" => app.winamp.open_presets = true,
            // A headphone correction saved as a preset, and in use.
            "eq-user-presets" => {
                let bands_db = [1.2, 0.0, -1.9, -2.0, 0.0, 1.6, 1.6, 2.6, 0.0, -4.4];
                app.settings.eq_user_presets = vec![crate::settings::UserEqPreset {
                    name: "AirPods".into(),
                    preamp_db: -3.0,
                    bands_db,
                }];
                app.settings.eq_on = true;
                app.settings.eq_preamp_db = -3.0;
                app.settings.eq_bands_db = bands_db;
            }
            // A preset imported from Spotify's app beside one saved here.
            "eq-spotify-presets" => {
                app.settings.eq_spotify_presets = vec![crate::settings::UserEqPreset {
                    name: "Low/High 2:1".into(),
                    preamp_db: 0.0,
                    bands_db: [3.0, 2.4, 0.7, 0.2, 0.1, 0.0, 0.0, 0.4, 0.9, 1.8],
                }];
                app.settings.eq_user_presets = vec![crate::settings::UserEqPreset {
                    name: "AirPods".into(),
                    preamp_db: -3.0,
                    bands_db: [1.2, 0.0, -1.9, -2.0, 0.0, 1.6, 1.6, 2.6, 0.0, -4.4],
                }];
                app.settings.eq_on = true;
            }
            "art" => app.settings.art_expanded = true,
            "folders" => {
                use crate::player::RootlistEntry;
                let uri = |index: usize| format!("spotify:playlist:pl{index}");
                app.rootlist = vec![
                    RootlistEntry::FolderStart {
                        id: "f1".into(),
                        name: "Focus".into(),
                    },
                    RootlistEntry::Playlist(uri(1)),
                    RootlistEntry::Playlist(uri(2)),
                    RootlistEntry::FolderEnd,
                    RootlistEntry::FolderStart {
                        id: "f2".into(),
                        name: "Weekend".into(),
                    },
                    RootlistEntry::Playlist(uri(3)),
                    RootlistEntry::FolderEnd,
                    RootlistEntry::Playlist(uri(4)),
                    RootlistEntry::Playlist(uri(5)),
                ];
                app.collapsed_folders = vec!["f2".into()];
            }
            "small" => app.settings.skin_scale = Some(1),
            "windows-taskbar" => app.demo_windows_controls = true,
            "start-in-tray" => {
                app.autostart = Some(fastframe_autostart::State::On(
                    fastframe_autostart::Start::Hidden,
                ));
            }
            "compact" => {
                app.settings.sidebar_compact = true;
                app.settings.tracklist_compact = true;
            }
            "eq-shade" => {
                app.settings.eq_open = true;
                app.settings.eq_shaded = true;
            }
            "milkdrop" => app.settings.milkdrop_open = true,
            "pins" => {
                app.settings.pinned_contexts =
                    vec!["spotify:playlist:pl2".into(), "spotify:playlist:pl4".into()];
            }
            "sorted" => {
                app.table_sorts.insert(
                    Page::Playlist("pl1".into()),
                    crate::model::TableSort {
                        column: crate::model::SortColumn::Added,
                        ascending: false,
                    },
                );
            }
            "lyrics" | "lyrics-fullscreen" => {
                app.lyrics_uri = app.now_playing().map(|now| now.uri);
                app.lyrics = Loadable::Loaded(Some(sample_lyrics()));
                app.lyrics_following = true;
                app.show_lyrics_panel = true;
                if surface == "lyrics-fullscreen" {
                    app.actions.push(Action::SetLyricsFullscreen(true));
                }
            }
            // Full-screen lyrics drawn in the window as it is, for shots at
            // a chosen size, which a real full screen would override.
            "lyrics-fullscreen-view" | "lyrics-fullscreen-instrumental" => {
                app.lyrics_uri = app.now_playing().map(|now| now.uri);
                let mut lyrics = sample_lyrics();
                lyrics.instrumental = surface == "lyrics-fullscreen-instrumental";
                app.lyrics = Loadable::Loaded(Some(lyrics));
                app.lyrics_following = true;
                app.show_lyrics_panel = true;
                app.lyrics_fullscreen = Some(false);
            }
            // Emoji in titles, artists, playlist names and lyrics: joined
            // sequences, skin tones, flags and keycaps. Give it after
            // `lyrics` to put emoji in the words too.
            "emoji" => {
                let titles = [
                    ("Road Trip 🚗💨", "The Wanderers 🌵"),
                    ("Family 👨‍👩‍👧 Sunday", "Kasia 👋🏽"),
                    ("🇮🇹 Estate", "Nove 9️⃣"),
                    ("Heartbeat ❤️‍🔥", "Pulse"),
                    ("Rainbow 🏳️‍🌈 Parade", "Colours ✨"),
                    ("Night Drive 🌙", "Neon 🎧"),
                ];
                let rename = |track: &mut Track, (title, artist): (&str, &str)| {
                    track.name = title.to_string();
                    if let Some(first) = track.artists.first_mut() {
                        first.name = artist.to_string();
                    }
                };
                if let Some(page) = app.playlist_pages.get_mut("pl1") {
                    for (entry, names) in page.items.items.iter_mut().zip(titles) {
                        if let Some(PlayableItem::Track(track)) = &mut entry.item {
                            rename(track, names);
                        }
                    }
                    page.items.revision += 1;
                }
                if let Loadable::Loaded(queue) = &mut app.queue {
                    for (item, names) in queue.queue.iter_mut().zip(titles) {
                        if let PlayableItem::Track(track) = item {
                            rename(track, names);
                        }
                    }
                }
                if let Some(remote) = &mut app.remote
                    && let Some(PlayableItem::Track(track)) = &mut remote.state.item
                {
                    rename(track, titles[0]);
                }
                if let Some(track) = app.track_cache.get_mut("trk0") {
                    rename(track, titles[0]);
                }
                if let Loadable::Loaded(playlists) = &mut app.library.playlists {
                    let names = ["☕ Morning", "Gym 💪🏿", "🎄 Christmas"];
                    for (playlist, name) in playlists.iter_mut().skip(3).zip(names) {
                        playlist.name = name.to_string();
                    }
                }
                // Text fields: the top bar's search and, with `create`, the
                // new playlist's name.
                app.search.query = "road trip 🚗".into();
                if let Some(Dialog::CreatePlaylist { name, .. }) = &mut app.dialog {
                    *name = "Autumn drives 🍂🚗".into();
                }
                if let Loadable::Loaded(Some(lyrics)) = &mut app.lyrics {
                    let marks = ["🌃", "🪟", "📻", "🛣️", "⛽", "🗺️", "🌌", "🥰"];
                    for (line, mark) in lyrics.lines.iter_mut().zip(marks.iter().cycle()) {
                        line.text = format!("{} {mark}", line.text);
                    }
                }
            }
            // Titles in scripts the interface font does not cover.
            "scripts" => {
                let titles = [
                    ("\u{591c}\u{306b}\u{99c6}\u{3051}\u{308b}", "YOASOBI"),
                    (
                        "\u{8d77}\u{98ce}\u{4e86}",
                        "\u{4e70}\u{8fa3}\u{6912}\u{4e5f}\u{7528}\u{5238}",
                    ),
                    (
                        "\u{bd04}\u{c5ec}\u{b984}\u{ac00}\u{c744}\u{aca8}\u{c6b8} (Still Life)",
                        "BIGBANG",
                    ),
                    (
                        "\u{6253}\u{4e0a}\u{82b1}\u{706b}",
                        "DAOKO, \u{7c73}\u{6d25}\u{7384}\u{5e2b}",
                    ),
                    (
                        "\u{5149}\u{5e74}\u{4e4b}\u{5916}",
                        "G.E.M. \u{9093}\u{7d2b}\u{68cb}",
                    ),
                    ("\u{bc24}\u{d3b8}\u{c9c0}", "IU"),
                    ("Lemon", "\u{7c73}\u{6d25}\u{7384}\u{5e2b}"),
                    (
                        "\u{7ea2}\u{8272}\u{9ad8}\u{8ddf}\u{978b}",
                        "\u{8521}\u{5065}\u{96c5}",
                    ),
                ];
                let rename = |track: &mut Track, (title, artist): (&str, &str)| {
                    track.name = title.to_string();
                    track.artists = vec![ArtistRef {
                        id: None,
                        name: artist.to_string(),
                        uri: None,
                    }];
                };
                if let Some(page) = app.playlist_pages.get_mut("pl1") {
                    for (entry, names) in page.items.items.iter_mut().zip(titles) {
                        if let Some(PlayableItem::Track(track)) = &mut entry.item {
                            rename(track, names);
                        }
                    }
                }
                if let Loadable::Loaded(queue) = &mut app.queue {
                    for (item, names) in queue.queue.iter_mut().zip(titles) {
                        if let PlayableItem::Track(track) = item {
                            rename(track, names);
                        }
                    }
                }
                if let Some(remote) = &mut app.remote
                    && let Some(PlayableItem::Track(track)) = &mut remote.state.item
                {
                    rename(track, titles[0]);
                }
                if let Some(track) = app.track_cache.get_mut("trk0") {
                    rename(track, titles[0]);
                }
                if let Loadable::Loaded(playlists) = &mut app.library.playlists {
                    let names = [
                        "\u{901a}\u{52e4}\u{306e}BGM",
                        "\u{7761}\u{524d}\u{6b4c}\u{5355}",
                        "\u{cd9c}\u{adfc}\u{ae38} \u{d50c}\u{b808}\u{c774}\u{b9ac}\u{c2a4}\u{d2b8}",
                    ];
                    for (playlist, name) in playlists.iter_mut().skip(3).zip(names) {
                        playlist.name = name.to_string();
                    }
                }
            }
            // A Spotify app of one's own, in use.
            "faster" => {
                let id = "8f2c1d0e4a6b4c3d9e7f5a1b2c3d4e5f".to_string();
                app.settings.web_client_id = Some(id.clone());
                app.web_app = Some(id);
            }
            _ => {}
        }
    }
    // Fixtures assign panel flags directly, bypassing the toggles' mutual
    // exclusion: the queue wins, so staged states never show both panels.
    if app.show_queue_panel {
        app.show_lyrics_panel = false;
    }
}

#[cfg(test)]
mod tests {
    /// Across, a point on the player bar's cover in the 1280 x 800 window:
    /// round 177 put the heart and the add button before it.
    const NOW_PLAYING_COVER_X: f32 = 386.0;

    use super::*;
    use crate::app::AppOptions;
    use crate::paths::AppDirs;
    use crate::settings::Settings;
    use std::sync::Arc;

    fn accessible_app(name: &str) -> (egui::Context, App) {
        // One folder per run, emptied on first use: a process id is reused,
        // and an old run's files would otherwise show up in this one. Each
        // call gets its own folder inside it, so two tests that pass the same
        // name never share files.
        static RUN: std::sync::OnceLock<std::path::PathBuf> = std::sync::OnceLock::new();
        static CALLS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let run = RUN.get_or_init(|| {
            let temp = std::env::temp_dir();
            // Earlier runs leave only their empty run folders. Those an hour
            // old go; a folder with anything in it, or a run starting now,
            // is never touched.
            for entry in std::fs::read_dir(&temp).into_iter().flatten().flatten() {
                let ours = entry
                    .file_name()
                    .to_string_lossy()
                    .starts_with("spotifast-a11y-run-");
                let old = entry
                    .metadata()
                    .and_then(|metadata| metadata.modified())
                    .ok()
                    .and_then(|modified| modified.elapsed().ok())
                    .is_some_and(|age| age > std::time::Duration::from_secs(60 * 60));
                if ours && old {
                    let _ = std::fs::remove_dir(entry.path());
                }
            }
            let run = temp.join(format!("spotifast-a11y-run-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&run);
            run
        });
        let call = CALLS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let root = run.join(format!("{call}-{name}"));
        // The harness runs each test on a thread of its own and has no hook
        // for the end of a run, so each test's folder goes when its thread
        // ends. A file another thread still holds open stays behind.
        struct Leftovers(Vec<std::path::PathBuf>);
        impl Drop for Leftovers {
            fn drop(&mut self) {
                for folder in &self.0 {
                    let _ = std::fs::remove_dir_all(folder);
                }
            }
        }
        thread_local! {
            static LEFTOVERS: std::cell::RefCell<Leftovers> =
                const { std::cell::RefCell::new(Leftovers(Vec::new())) };
        }
        LEFTOVERS.with(|leftovers| leftovers.borrow_mut().0.push(root.clone()));
        let ctx = egui::Context::default();
        ctx.enable_accesskit();
        let waker = crate::backend::Waker::default();
        waker.attach(&ctx);
        let mut app = App::new(
            &waker,
            AppDirs {
                config: root.join("config"),
                state: root.join("state"),
                cache: root.join("cache"),
            },
            Settings::default(),
            AppOptions {
                media_controls: false,
                restore_sign_in: false,
                tray: false,
                autostart: false,
            },
        );
        app.attach(&ctx);
        populate(&mut app);
        // These frames never advance the clock or take pictures.
        app.reveal_theme_changes = false;
        (ctx, app)
    }

    /// #576: the Library heading never runs under the header's buttons. It
    /// shrinks a little for a long translation and gives way entirely where
    /// the four views take its room, as they do in a narrow sidebar, but
    /// stays from the default width up.
    #[test]
    fn the_library_heading_never_overlaps_its_buttons() {
        fn texts(shape: &egui::epaint::Shape, out: &mut Vec<(String, egui::Rect)>) {
            match shape {
                egui::epaint::Shape::Text(text) => out.push((
                    text.galley.job.text.clone(),
                    text.galley.rect.translate(text.pos.to_vec2()),
                )),
                egui::epaint::Shape::Vec(shapes) => {
                    shapes.iter().for_each(|shape| texts(shape, out));
                }
                _ => {}
            }
        }
        for locale in [crate::i18n::Locale::English, crate::i18n::Locale::German] {
            for width in [210.0, 250.0, 320.0, 420.0] {
                let (ctx, mut app) = accessible_app("library-heading");
                app.locale = locale;
                app.settings.sidebar_width = width;
                let heading = crate::i18n::gettext(locale, "Library").into_owned();
                let search = crate::i18n::gettext(locale, "Search Your Library").into_owned();
                let mut last = None;
                for _ in 0..2 {
                    let mut output = ctx.run_ui(
                        egui::RawInput {
                            screen_rect: Some(egui::Rect::from_min_size(
                                egui::Pos2::ZERO,
                                egui::vec2(1280.0, 800.0),
                            )),
                            ..Default::default()
                        },
                        |ui| app.frame_ui(ui),
                    );
                    output.textures_delta.clear();
                    last = Some(output);
                }
                let output = last.unwrap();
                let mut drawn = Vec::new();
                output
                    .shapes
                    .iter()
                    .for_each(|shape| texts(&shape.shape, &mut drawn));
                let label = drawn
                    .iter()
                    .find(|(text, rect)| *text == heading && rect.top() < 300.0)
                    .map(|(_, rect)| *rect);
                let tree = output.platform_output.accesskit_update.unwrap();
                let button = tree
                    .nodes
                    .iter()
                    .find(|(_, node)| node.label() == Some(search.as_str()))
                    .and_then(|(_, node)| node.bounds())
                    .expect("the Search Your Library button");
                if let Some(label) = label {
                    assert!(
                        f64::from(label.right()) <= button.x0,
                        "{locale:?} at {width}: the heading ends at {} but the button starts at {}",
                        label.right(),
                        button.x0
                    );
                }
                if width >= 320.0 {
                    assert!(
                        label.is_some(),
                        "{locale:?} at {width}: the heading has room"
                    );
                }
                app.backend.shutdown();
            }
        }
    }

    #[test]
    fn change_cover_button_dispatches_the_native_picker_action() {
        let (ctx, mut app) = accessible_app("cover-button");
        app.dialog = Some(Dialog::EditPlaylist {
            id: "pl1".into(),
            name: "Test".into(),
            description: String::new(),
            public: Some(false),
            cover: Default::default(),
        });
        let _ = accessible_frame(&ctx, &mut app, vec![]);
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        let button = accessible_node(&tree, "Change cover", egui::accesskit::Role::Button);
        let _ = accessible_frame(
            &ctx,
            &mut app,
            vec![accessible_action(
                button,
                egui::accesskit::Action::Click,
                None,
            )],
        );
        let Some(Dialog::EditPlaylist { cover, .. }) = &app.dialog else {
            panic!()
        };
        assert!(cover.request.is_some());
        app.backend.shutdown();
    }

    #[test]
    fn cover_editing_fits_large_and_narrow_windows_in_both_themes() {
        for (width, height) in [(1240.0, 800.0), (760.0, 520.0)] {
            for light in [false, true] {
                let (ctx, mut app) = accessible_app("cover-dialog");
                app.open(Page::Playlist("pl1".into()));
                app.dialog = Some(Dialog::EditPlaylist {
                    id: "pl1".into(),
                    name: "Test".into(),
                    description: String::new(),
                    public: Some(false),
                    cover: Default::default(),
                });
                if light {
                    app.settings.theme = crate::settings::ThemeChoice::Light;
                    app.actions.push(Action::SettingsChanged);
                }
                if let Some(Dialog::EditPlaylist { cover, .. }) = &mut app.dialog {
                    cover.error = Some("Spotify refused this cover. Check that you own the playlist, then sign in again to grant image upload permission.".into());
                }
                for _ in 0..3 {
                    let mut output = ctx.run_ui(
                        egui::RawInput {
                            screen_rect: Some(egui::Rect::from_min_size(
                                egui::Pos2::ZERO,
                                egui::vec2(width, height),
                            )),
                            ..Default::default()
                        },
                        |ui| app.frame_ui(ui),
                    );
                    output.textures_delta.clear();
                }
                let rect = app.dialog_rect.unwrap();
                assert!(rect.left() >= 0.0 && rect.top() >= 0.0, "{rect:?}");
                assert!(rect.right() <= width && rect.bottom() <= height, "{rect:?}");
                app.backend.shutdown();
            }
        }
    }

    fn accessible_frame(
        ctx: &egui::Context,
        app: &mut App,
        events: Vec<egui::Event>,
    ) -> egui::accesskit::TreeUpdate {
        accessible_frame_height(ctx, app, events, 800.0)
    }

    fn accessible_frame_height(
        ctx: &egui::Context,
        app: &mut App,
        events: Vec<egui::Event>,
        height: f32,
    ) -> egui::accesskit::TreeUpdate {
        let mut output = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(1280.0, height),
                )),
                events,
                ..Default::default()
            },
            |ui| app.frame_ui(ui),
        );
        output.textures_delta.clear();
        output
            .platform_output
            .accesskit_update
            .expect("screen-reader tree")
    }

    /// Every real name in the demo's data: songs, albums, artists,
    /// playlists, podcasts, episodes and people, read from what the demo
    /// loaded. Names kept real by design are left out: folders, devices,
    /// "Spotify", and names too short to look for safely.
    fn vacuum_real_names(app: &App) -> std::collections::BTreeSet<String> {
        let mut dumps: Vec<String> = vec![
            format!("{:?}", app.library.playlists.get()),
            format!("{:?}", app.library.liked.items),
            format!("{:?}", app.library.albums.items),
            format!("{:?}", app.library.artists.items),
            format!("{:?}", app.library.shows.items),
            format!("{:?}", app.library.episodes.items),
            format!("{:?}", app.home.recently_played.get()),
            format!("{:?}", app.home.top_artists.get()),
            format!("{:?}", app.home.top_tracks.get()),
            format!("{:?}", app.home.top_songs.get()),
            format!("{:?}", app.home.recommendations.get()),
            format!("{:?}", app.home.made_for_you.get()),
            format!("{:?}", app.home.top_mixes.get()),
            format!("{:?}", app.home.new_releases.get()),
            format!("{:?}", app.home.new_release_tracks.get()),
            format!("{:?}", app.home.podcasts),
            format!("{:?}", app.recents.items),
            format!("{:?}", app.search.results.get()),
            format!("{:?}", app.queue.get()),
            format!("{:?}", app.friends.get()),
            format!("{:?}", app.user_names),
            format!("{:?}", app.user),
            format!("{:?}", app.now_playing()),
        ];
        for page in app.playlist_pages.values() {
            dumps.push(format!("{:?} {:?}", page.playlist.get(), page.items.items));
        }
        for page in app.album_pages.values() {
            dumps.push(format!("{:?} {:?}", page.album.get(), page.tracks.items));
        }
        for page in app.artist_pages.values() {
            dumps.push(format!(
                "{:?} {:?} {:?}",
                page.artist.get(),
                page.top_tracks.get(),
                page.related.get()
            ));
            for albums in page.albums.values() {
                dumps.push(format!("{:?}", albums.items));
            }
        }
        for page in app.show_pages.values() {
            dumps.push(format!("{:?} {:?}", page.show.get(), page.episodes.items));
        }
        let field = regex::Regex::new(
            r#"\b(?:name|title|display_name|publisher|album_name|user_name|subtitle): (?:Some\()?"((?:[^"\\]|\\.)*)""#,
        )
        .unwrap();
        let kept: std::collections::HashSet<String> = app
            .rootlist
            .iter()
            .filter_map(|entry| match entry {
                crate::player::RootlistEntry::FolderStart { name, .. } => Some(name.clone()),
                _ => None,
            })
            .chain(app.devices.iter().map(|device| device.name.clone()))
            .chain(["Spotify".to_string()])
            .collect();
        let mut names = std::collections::BTreeSet::new();
        for dump in dumps {
            for captures in field.captures_iter(&dump) {
                let name = captures[1].replace("\\\"", "\"").replace("\\\\", "\\");
                let name = name.trim();
                if name.chars().count() >= 4 && !kept.contains(name) {
                    names.insert(name.to_string());
                }
            }
        }
        names
    }

    /// One frame, with every string drawn and every label the screen
    /// reader is given.
    fn vacuum_frame(ctx: &egui::Context, app: &mut App) -> Vec<String> {
        vacuum_frame_sized(ctx, app, egui::vec2(1280.0, 800.0))
    }

    /// As [`vacuum_frame`], in a window of `size`.
    fn vacuum_frame_sized(ctx: &egui::Context, app: &mut App, size: egui::Vec2) -> Vec<String> {
        vacuum_seen(ctx, size, |ui| app.frame_ui(ui))
    }

    /// Every string `draw` paints in a window of `size`, and every label
    /// the screen reader is given.
    fn vacuum_seen(
        ctx: &egui::Context,
        size: egui::Vec2,
        mut draw: impl FnMut(&mut egui::Ui),
    ) -> Vec<String> {
        fn texts(shape: &egui::epaint::Shape, out: &mut Vec<String>) {
            match shape {
                egui::epaint::Shape::Text(text) => out.push(text.galley.job.text.clone()),
                egui::epaint::Shape::Vec(shapes) => {
                    shapes.iter().for_each(|shape| texts(shape, out))
                }
                _ => {}
            }
        }
        let mut output = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
                ..Default::default()
            },
            |ui| draw(ui),
        );
        output.textures_delta.clear();
        let mut seen = Vec::new();
        output
            .shapes
            .iter()
            .for_each(|shape| texts(&shape.shape, &mut seen));
        if let Some(tree) = output.platform_output.accesskit_update {
            for (_, node) in tree.nodes {
                seen.extend(node.label().map(str::to_owned));
                seen.extend(node.value().map(str::to_owned));
                seen.extend(node.description().map(str::to_owned));
                seen.extend(node.placeholder().map(str::to_owned));
            }
        }
        seen
    }

    /// Vacuum's promise: with it on, and your own things replaced too, no
    /// real name of a song, album, artist, playlist, podcast or person is
    /// drawn, given to the screen reader, put in the window's title or the
    /// system's media controls, and no real picture is asked for, on any
    /// page or panel.
    #[cfg(feature = "demo")]
    #[test]
    fn vacuum_shows_no_real_name_or_picture_anywhere() {
        let (ctx, mut app) = accessible_app("vacuum-leaks");
        apply_flags(&mut app, None, Some("folders"));
        let real = vacuum_real_names(&app);
        assert!(real.len() > 50, "the demo's names: {}", real.len());
        // Asked for before Vacuum was on: those are allowed.
        let before: std::collections::HashSet<String> =
            app.backend.art().requested().into_iter().collect();
        app.settings.vacuum = crate::settings::VacuumSettings {
            on: true,
            replace_own_profile: true,
            replace_own_playlists: true,
            hide_artist_descriptions: false,
            hide_playlist_descriptions: false,
            pictures: crate::vacuum::gate::Pictures::Generated,
            ..Default::default()
        };
        // An upcoming release on the artist page, named as a real album.
        app.artist_prereleases.insert(
            artist(0).uri,
            crate::prerelease::UpcomingRelease {
                uri: "spotify:album:upcoming".into(),
                name: app.library.albums.items[0].album.name.clone(),
                images: image(1),
                release_unix: Timestamp::now().as_second() + 14 * 86400,
            },
        );
        let mut leaks: std::collections::BTreeMap<String, std::collections::BTreeSet<String>> =
            Default::default();
        let mut check = |place: &str, seen: &[String]| {
            // The app's own credit in About names its author, who shares a
            // first name with the demo's account.
            for text in seen.iter().filter(|text| !text.contains("Carmine Paolino")) {
                for name in &real {
                    if text.contains(name.as_str()) {
                        leaks
                            .entry(format!("{name:?}"))
                            .or_default()
                            .insert(format!("{place}: {text:?}"));
                    }
                }
            }
        };
        let pages = [
            Page::Home,
            Page::Search,
            Page::Playlist("pl1".into()),
            Page::Playlist("pl0".into()),
            Page::Album("alb0".into()),
            Page::Artist("art0".into()),
            Page::Show("sh0".into()),
            Page::LikedSongs,
            Page::Albums,
            Page::Artists,
            Page::Podcasts,
            Page::Episodes,
            Page::TopSongs,
            Page::NewReleases,
            Page::Queue,
            Page::Settings,
        ];
        for (panel, page) in pages.iter().enumerate() {
            app.show_queue_panel = panel % 3 == 0;
            app.show_friends_panel = panel % 3 == 1;
            app.show_lyrics_panel = panel % 3 == 2;
            app.open(page.clone());
            for _ in 0..3 {
                let seen = vacuum_frame(&ctx, &mut app);
                check(&format!("{page:?}"), &seen);
            }
        }
        // The views the flags open: the map on Home and in the sidebar,
        // cards, friends and lyrics.
        for flags in [
            "friends",
            "lyrics",
            "playlist-map,folders",
            "library-grid",
            "sidebar-map",
            "map-circles",
        ] {
            apply_flags(&mut app, None, Some(flags));
            app.open(Page::Home);
            for _ in 0..3 {
                let seen = vacuum_frame(&ctx, &mut app);
                check(flags, &seen);
            }
        }
        // A wide window, where a playlist shows who added each song.
        app.settings.sidebar_map = false;
        app.show_queue_panel = false;
        app.show_lyrics_panel = false;
        app.show_friends_panel = false;
        app.open(Page::Playlist("pl1".into()));
        for _ in 0..3 {
            let seen = vacuum_frame_sized(&ctx, &mut app, egui::vec2(2200.0, 1000.0));
            check("wide playlist", &seen);
        }
        // The playlists offered by Add to playlist.
        let offered: Vec<String> = app
            .editable_playlists()
            .into_iter()
            .map(|(_, name)| name)
            .collect();
        check("add to playlist", &offered);
        // The heart's checklist, which shows each playlist with its cover.
        let item = PlayableItem::Track(track(0));
        let mut checks = crate::ui::widgets::PlaylistChecks::new(&app, &item, true);
        let mut query = String::new();
        for _ in 0..3 {
            let seen = vacuum_seen(&ctx, egui::vec2(760.0, 620.0), |ui| {
                crate::ui::widgets::playlist_picker(
                    ui,
                    &mut app,
                    std::slice::from_ref(&item),
                    &mut query,
                    Some(&mut checks),
                );
            });
            check("heart checklist", &seen);
        }
        // A search for a stand-in shows the stand-in and asks for the real
        // thing.
        let stand_in = crate::vacuum::gate::artist("Bonobo").into_owned();
        app.apply(Action::Search(stand_in.clone()), &ctx);
        assert_eq!(app.search.query, stand_in, "the field keeps the stand-in");
        assert_eq!(
            app.search.committed, "Bonobo",
            "Spotify is asked for the real name"
        );
        for _ in 0..3 {
            let seen = vacuum_frame(&ctx, &mut app);
            check("search by stand-in", &seen);
        }
        check(
            "media controls payload",
            &[format!("{:?}", app.media_state(None))],
        );
        let now = app.now_playing_shown();
        check(
            "now playing",
            &[now
                .as_ref()
                .map(|now| format!("{} {} {}", now.title, now.subtitle, now.album_name))
                .unwrap_or_default()],
        );
        check("window title", &[app.window_title_text()]);
        check("media controls", &[app.control_snapshot()]);
        // What a Windows Media Player skin's scripts are given to draw.
        check("skin", &[format!("{:?}", app.wmp_deck())]);
        let pictures: Vec<String> = app
            .backend
            .art()
            .requested()
            .into_iter()
            .filter(|uri| {
                uri.starts_with("http")
                    && !crate::vacuum::museums::is_museum_image(uri)
                    && !before.contains(uri)
            })
            .collect();
        app.backend.shutdown();
        crate::vacuum::gate::set(None);
        assert!(
            pictures.is_empty() && leaks.is_empty(),
            "real pictures asked for: {pictures:#?}\n{} real names shown: {leaks:#?}",
            leaks.len()
        );
    }

    /// Alt+Shift+D switches Vacuum on and off, as in the extension: on,
    /// the next frame holds only stand-ins; off, everything real comes back
    /// at once, without a restart. A page about popularity shows a notice
    /// until Show anyway.
    #[test]
    fn vacuum_switches_at_once_and_hides_pages_until_asked() {
        use egui::accesskit::{Action as Do, Role};
        let (ctx, mut app) = accessible_app("vacuum-toggle");
        let real = vacuum_real_names(&app);
        let shortcut = || egui::Event::Key {
            key: egui::Key::D,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::ALT | egui::Modifiers::SHIFT,
        };
        let leaks = |seen: &[String]| {
            seen.iter()
                .filter(|text| real.iter().any(|name| text.contains(name.as_str())))
                .cloned()
                .collect::<Vec<_>>()
        };
        let frame = |app: &mut App, events: Vec<egui::Event>| {
            let mut output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(1280.0, 800.0),
                    )),
                    events,
                    ..Default::default()
                },
                |ui| app.frame_ui(ui),
            );
            output.textures_delta.clear();
        };
        let seen = vacuum_frame(&ctx, &mut app);
        assert!(!leaks(&seen).is_empty(), "off, the real names show");

        frame(&mut app, vec![shortcut()]);
        app.apply_actions(&ctx);
        assert!(app.settings.vacuum.on, "the shortcut switched it on");
        app.settings.vacuum.pictures = crate::vacuum::gate::Pictures::Generated;
        app.settings.vacuum.replace_own_playlists = true;
        app.settings.vacuum.replace_own_profile = true;
        let seen = vacuum_frame(&ctx, &mut app);
        assert_eq!(
            leaks(&seen),
            Vec::<String>::new(),
            "on, from the very next frame"
        );

        // Your top songs: a notice, then the page once asked.
        app.open(Page::TopSongs);
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        let anyway = accessible_node(&tree, "Show anyway", Role::Button);
        accessible_frame(
            &ctx,
            &mut app,
            vec![accessible_action(anyway, Do::Click, None)],
        );
        app.apply_actions(&ctx);
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        assert!(
            tree.nodes
                .iter()
                .all(|(_, node)| node.label() != Some("Show anyway")),
            "shown anyway"
        );

        frame(&mut app, vec![shortcut()]);
        app.apply_actions(&ctx);
        assert!(!app.settings.vacuum.on, "and off again");
        app.open(Page::Home);
        let seen = vacuum_frame(&ctx, &mut app);
        assert!(!leaks(&seen).is_empty(), "everything real again at once");
        assert!(!crate::vacuum::gate::on());
        app.backend.shutdown();
    }

    /// A typed round of the guessing game, blanked: while the song is
    /// guessed nothing on screen, in the window's title or the media
    /// controls says what it is, and its lyrics and the queue are hidden;
    /// answering and revealing scores it, keeps it in the record and shows
    /// the real song; the next song is hidden from the frame Next is
    /// pressed; a song from elsewhere, or one already guessed, is not
    /// guessed or hidden; a round left before its reveal is not kept; the
    /// search box keeps what was typed; ending the game lets everything be
    /// real again.
    #[cfg(feature = "demo")]
    #[test]
    fn a_guessing_game_round_hides_the_song_until_it_is_revealed() {
        use crate::game::{Category, Hiding, LIBRARY, Mode, Session, Setup};
        let (ctx, mut app) = accessible_app("guessing-game");
        apply_flags(&mut app, None, Some("lyrics"));
        let Some(PlayableItem::Track(track)) = app.now_playing_item() else {
            panic!("the demo plays a song");
        };
        let (title, artist) = (track.name.clone(), track.artists[0].name.clone());
        // The queue's first song is the game's second.
        let next = app
            .queue
            .get()
            .and_then(|queue| queue.queue.first().cloned())
            .and_then(|item| match item {
                PlayableItem::Track(next) => Some(next),
                _ => None,
            })
            .expect("the demo queues a song");
        app.search.query = "beatles".into();
        app.apply(Action::OpenGame(None), &ctx);
        assert_eq!(app.page(), &Page::Game);
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        accessible_node(&tree, "Start", egui::accesskit::Role::Button);

        app.game = Some(Session {
            setup: Setup {
                mode: Mode::Typed,
                hiding: Hiding::Blanked,
                grid: 9,
            },
            source: LIBRARY.into(),
            songs: vec![track.clone(), next.clone()],
            ..Default::default()
        });
        app.sync_game(&ctx);
        assert!(app.game_hiding().is_some(), "a round is being guessed");
        let started = app
            .game
            .as_ref()
            .unwrap()
            .round
            .as_ref()
            .unwrap()
            .started_ms;
        let deadline = app
            .game
            .as_ref()
            .unwrap()
            .round
            .as_ref()
            .unwrap()
            .deadline_ms;
        assert!(
            started <= 5_000 || deadline >= started + 30_000,
            "a song joined late still gets half a minute"
        );
        let seen = vacuum_frame(&ctx, &mut app);
        let shown = |seen: &[String], name: &str| seen.iter().any(|text| text.contains(name));
        assert!(
            !shown(&seen, &title) && !shown(&seen, &artist),
            "blanked while guessed"
        );
        assert!(!app.window_title_text().contains(&title));
        assert!(!format!("{:?}", app.media_state(None)).contains(&title));
        assert!(
            shown(&seen, "Lyrics are hidden while you guess"),
            "the words would give it away"
        );
        assert!(
            !shown(&seen, &next.name),
            "the queue would name the next song"
        );
        assert_eq!(app.search.query, "beatles", "the search box is left alone");

        let round = app.game.as_mut().unwrap().round.as_mut().unwrap();
        round.answers.insert(Category::Title, title.to_lowercase());
        round.answers.insert(Category::Artist, artist.clone());
        app.apply(Action::RevealRound, &ctx);
        let round = app.game.as_ref().unwrap().round.as_ref().unwrap();
        assert!(round.revealed && round.recorded);
        assert_eq!(round.got.get(&Category::Title), Some(&true));
        assert_eq!(round.got.get(&Category::Artist), Some(&true));
        assert!(round.points >= 3);
        assert_eq!(app.game_record.rounds.len(), 1, "kept in the record");
        assert!(app.game_hiding().is_none());
        let seen = vacuum_frame(&ctx, &mut app);
        assert!(shown(&seen, &title), "the reveal shows the real song");
        assert!(
            !shown(&seen, &next.name),
            "the queue stays hidden at the reveal"
        );

        // Next: the next song is hidden from the same frame, before its
        // round begins.
        app.apply(Action::NextGameSong, &ctx);
        vacuum_frame(&ctx, &mut app);
        assert_eq!(app.now_playing().map(|now| now.uri), Some(next.uri.clone()));
        assert!(app.game_hiding().is_some(), "hidden before its round");
        assert!(!format!("{:?}", app.media_state(None)).contains(&next.name));
        assert!(!app.window_title_text().contains(&next.name));
        app.sync_game(&ctx);
        assert_eq!(
            app.game.as_ref().unwrap().round.as_ref().unwrap().track.uri,
            next.uri
        );

        // Ending the game mid-guess keeps nothing of that round.
        app.apply(Action::EndGame, &ctx);
        assert_eq!(app.game_record.rounds.len(), 1, "a round left is not kept");
        assert!(app.game.is_none());
        assert_eq!(app.search.query, "beatles");
        vacuum_frame(&ctx, &mut app);
        assert!(
            !crate::vacuum::gate::on(),
            "nothing hidden once the game ends"
        );
        app.backend.shutdown();
    }

    /// With Vacuum on, an artist's Popular songs and their play counts still
    /// show, and an album's Plays; Hide popularity, off by default, hides
    /// them all.
    #[test]
    fn vacuums_hide_popularity_hides_every_count() {
        let (ctx, mut app) = accessible_app("vacuum-popularity");
        assert!(!app.settings.vacuum.hide_popularity, "off by default");
        let older: crate::settings::Settings = serde_json::from_str("{}").unwrap();
        assert!(!older.vacuum.hide_popularity);
        let painted_on = |app: &mut App, page: Page| {
            // Vacuum lets the pages go when it changes; read them again.
            vacuum_frame(&ctx, app);
            populate(app);
            app.open(page);
            vacuum_frame(&ctx, app);
            let counts: Vec<String> = app
                .play_counts
                .values()
                .map(|count| crate::util::format_count(*count))
                .collect();
            let painted = vacuum_frame(&ctx, app);
            (
                painted.iter().any(|text| counts.contains(text)),
                painted.iter().any(|text| text == "Popular"),
            )
        };
        app.settings.vacuum.on = true;
        let (counts, popular) = painted_on(&mut app, Page::Artist("art0".into()));
        assert!(popular, "Vacuum on, Popular stays");
        assert!(counts, "and its play counts");
        let (counts, _) = painted_on(&mut app, Page::Album("alb0".into()));
        assert!(counts, "an album's Plays stay too");

        app.settings.vacuum.hide_popularity = true;
        let (counts, popular) = painted_on(&mut app, Page::Artist("art0".into()));
        assert!(!popular, "Hide popularity hides Popular");
        assert!(!counts, "and every count");
        let (counts, _) = painted_on(&mut app, Page::Album("alb0".into()));
        assert!(!counts, "an album's Plays too");
        app.backend.shutdown();
    }

    /// With Vacuum on, the search box holds the stand-in of what was typed;
    /// a blanked game round never turns it back into the real name, and
    /// switching Vacuum off afterwards does.
    #[test]
    fn a_blanked_game_with_vacuum_on_keeps_the_search_box_disguised() {
        use crate::game::{Hiding, LIBRARY, Mode, Session, Setup};
        use crate::vacuum::gate::{self, Level};
        let (ctx, mut app) = accessible_app("guessing-game-vacuum");
        app.settings.vacuum.on = true;
        app.settings.vacuum.pictures = gate::Pictures::Generated;
        let Some(PlayableItem::Track(track)) = app.now_playing_item() else {
            panic!("the demo plays a song");
        };
        let artist = track.artists[0].name.clone();
        app.search.query = artist.clone();
        vacuum_frame(&ctx, &mut app);
        let disguised = app.search.query.clone();
        assert_ne!(disguised, artist, "Vacuum shows the stand-in");

        app.game = Some(Session {
            setup: Setup {
                mode: Mode::Typed,
                hiding: Hiding::Blanked,
                grid: 9,
            },
            source: LIBRARY.into(),
            songs: vec![track.clone()],
            ..Default::default()
        });
        app.sync_game(&ctx);
        vacuum_frame(&ctx, &mut app);
        assert!(gate::at(Level::Blanked), "the round is blanked");
        assert_eq!(
            app.search.query, disguised,
            "the real name never shows in the search box"
        );
        // A search submitted while blanked keeps what was typed.
        app.search.query = "beatles".into();
        app.apply(Action::Search("beatles".into()), &ctx);
        assert_eq!(app.search.query, "beatles", "not turned into ???");
        app.search.query = disguised.clone();
        app.apply(Action::Search(disguised.clone()), &ctx);
        app.apply(Action::RevealRound, &ctx);
        vacuum_frame(&ctx, &mut app);
        assert!(gate::at(Level::Disguised), "Vacuum again at the reveal");
        assert_eq!(app.search.query, disguised);

        app.apply(Action::EndGame, &ctx);
        app.settings.vacuum.on = false;
        vacuum_frame(&ctx, &mut app);
        assert!(!gate::on());
        assert_eq!(app.search.query, artist, "real again with Vacuum off");
        app.backend.shutdown();
    }

    /// The `nth` control named `label` with `role`, counted in reading
    /// order, for names a view gives more than one control.
    #[cfg(feature = "demo")]
    fn accessible_nth(
        tree: &egui::accesskit::TreeUpdate,
        label: &str,
        role: egui::accesskit::Role,
        nth: usize,
    ) -> egui::accesskit::NodeId {
        let mut found = tree
            .nodes
            .iter()
            .filter(|(_, node)| node.label() == Some(label) && node.role() == role)
            .filter_map(|(id, node)| node.bounds().map(|bounds| (*id, bounds)))
            .collect::<Vec<_>>();
        found.sort_by(|(_, a), (_, b)| (a.y0, a.x0).partial_cmp(&(b.y0, b.x0)).unwrap());
        found
            .get(nth)
            .unwrap_or_else(|| panic!("no {label:?} number {nth} with role {role:?}"))
            .0
    }

    #[test]
    fn artist_upcoming_card_opens_countdown_without_saving_or_playing() {
        let (ctx, mut app) = accessible_app("artist-upcoming");
        let uri = "spotify:prerelease:08LfxqlFRyEpd5h32mB8ho";
        let release_unix = Timestamp::now().as_second() + 14 * 86400;
        app.artist_prereleases.insert(
            artist(0).uri,
            crate::prerelease::UpcomingRelease {
                uri: uri.into(),
                name: "A new chapter".into(),
                images: image(1),
                release_unix,
            },
        );
        app.open(Page::Artist("art0".into()));
        let _ = accessible_frame_height(&ctx, &mut app, vec![], 1200.0);
        let tree = accessible_frame_height(&ctx, &mut app, vec![], 1200.0);
        let button = tree
            .nodes
            .iter()
            .find(|(_, node)| {
                node.role() == egui::accesskit::Role::Button
                    && node
                        .label()
                        .is_some_and(|label| label.starts_with("Release countdown: A new chapter"))
            })
            .expect("upcoming release is an accessible button")
            .0;
        let saved_before = app.saved.clone();
        let playing_before = app.playing_context_uri();
        let _ = accessible_frame_height(
            &ctx,
            &mut app,
            vec![accessible_action(
                button,
                egui::accesskit::Action::Click,
                None,
            )],
            1200.0,
        );
        assert_eq!(app.pending_spotify_link(), Some(uri));
        assert_eq!(
            app.saved, saved_before,
            "opening the countdown does not pre-save"
        );
        assert_eq!(
            app.playing_context_uri(),
            playing_before,
            "opening the countdown does not play"
        );
        app.backend.shutdown();
    }

    fn accessible_node(
        tree: &egui::accesskit::TreeUpdate,
        label: &str,
        role: egui::accesskit::Role,
    ) -> egui::accesskit::NodeId {
        tree.nodes
            .iter()
            .find(|(_, node)| node.label() == Some(label) && node.role() == role)
            .unwrap_or_else(|| panic!("missing {label:?} with role {role:?}"))
            .0
    }

    fn accessible_action(
        target: egui::accesskit::NodeId,
        action: egui::accesskit::Action,
        data: Option<egui::accesskit::ActionData>,
    ) -> egui::Event {
        egui::Event::AccessKitActionRequest(egui::accesskit::ActionRequest {
            target_tree: egui::accesskit::TreeId::ROOT,
            target_node: target,
            action,
            data,
        })
    }

    fn keyboard(key: egui::Key, modifiers: egui::Modifiers) -> egui::Event {
        egui::Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers,
        }
    }

    #[test]
    fn accessible_navigation_and_pause_work_without_a_pointer() {
        use egui::accesskit::{Action, Role};
        let (ctx, mut app) = accessible_app("navigate");
        accessible_frame(&ctx, &mut app, vec![]);
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        let liked = accessible_node(&tree, "Liked Songs", Role::Button);
        accessible_frame(
            &ctx,
            &mut app,
            vec![accessible_action(liked, Action::Click, None)],
        );
        // Clicked in the Library's pane, it opens there.
        assert_eq!(app.library_pane_page(), Some(&Page::LikedSongs));
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        let pause = accessible_node(&tree, "Pause", Role::Button);
        assert!(app.believed_playing());
        accessible_frame(
            &ctx,
            &mut app,
            vec![accessible_action(pause, Action::Focus, None)],
        );
        let tree = accessible_frame(
            &ctx,
            &mut app,
            vec![keyboard(egui::Key::Space, egui::Modifiers::NONE)],
        );
        assert!(
            !app.believed_playing(),
            "focused Space must pause once, without firing the global shortcut too"
        );
        assert_eq!(tree.focus, pause);
        app.backend.shutdown();
    }

    /// #990: Page Up/Down scroll the main page, Home/End jump to its ends.
    /// The selection, page, navigation history and playback state stay put,
    /// at a normal and a narrow window size in both themes.
    #[test]
    fn page_navigation_scrolls_the_main_page() {
        let command = if cfg!(target_os = "macos") {
            egui::Modifiers::MAC_CMD | egui::Modifiers::COMMAND
        } else {
            egui::Modifiers::CTRL | egui::Modifiers::COMMAND
        };
        for (width, height) in [(1280.0, 800.0), (800.0, 600.0)] {
            for light in [false, true] {
                let (ctx, mut app) =
                    accessible_app(&format!("page-navigation-{width}x{height}-{light}"));
                let page = Page::Playlist("pl1".into());
                app.open(page.clone());
                app.settings.theme = if light {
                    crate::settings::ThemeChoice::Light
                } else {
                    crate::settings::ThemeChoice::Dark
                };
                app.actions.push(Action::SettingsChanged);
                let scrolled = egui::Id::new(("page-scrolled", page.encode(), false));
                let mut time = 0.0;
                let mut frame = |app: &mut App, events: Vec<egui::Event>| -> f32 {
                    time += 1.0 / 60.0;
                    let mut output = ctx.run_ui(
                        egui::RawInput {
                            screen_rect: Some(egui::Rect::from_min_size(
                                egui::Pos2::ZERO,
                                egui::vec2(width, height),
                            )),
                            time: Some(time),
                            events,
                            ..Default::default()
                        },
                        |ui| app.frame_ui(ui),
                    );
                    output.textures_delta.clear();
                    ctx.data(|data| data.get_temp::<f32>(scrolled))
                        .unwrap_or(0.0)
                };
                let settle =
                    |app: &mut App, frame: &mut dyn FnMut(&mut App, Vec<egui::Event>) -> f32| {
                        let mut offset = 0.0;
                        for _ in 0..30 {
                            offset = frame(app, vec![]);
                        }
                        offset
                    };
                let press = |app: &mut App,
                             frame: &mut dyn FnMut(&mut App, Vec<egui::Event>) -> f32,
                             key: egui::Key| {
                    frame(app, vec![keyboard(key, egui::Modifiers::NONE)]);
                    settle(app, frame)
                };

                settle(&mut app, &mut frame);
                assert_eq!(
                    frame(&mut app, vec![]),
                    0.0,
                    "{width}x{height} light={light}"
                );
                assert_eq!(
                    app.palette.dark, !light,
                    "{width}x{height} light={light}: the theme applied"
                );

                // A real selection: Ctrl+A picks every song in the list.
                frame(&mut app, vec![keyboard(egui::Key::A, command)]);
                let selection = app.picked_rows(&page).cloned();
                assert!(
                    selection.as_ref().is_some_and(|rows| rows.len() > 10),
                    "{width}x{height} light={light}: the demo playlist selects"
                );
                let history = app.history.clone();
                let playing = app.now_playing().map(|now| (now.uri, now.playing));

                let first = press(&mut app, &mut frame, egui::Key::PageDown);
                assert!(
                    first > 0.0,
                    "{width}x{height} light={light}: Page Down scrolls"
                );
                let second = press(&mut app, &mut frame, egui::Key::PageDown);
                assert!(
                    second >= first,
                    "{width}x{height} light={light}: another Page Down grows or clamps"
                );
                let back = press(&mut app, &mut frame, egui::Key::PageUp);
                assert!(
                    back < second,
                    "{width}x{height} light={light}: Page Up moves back up"
                );
                let bottom = press(&mut app, &mut frame, egui::Key::End);
                assert!(
                    bottom > second,
                    "{width}x{height} light={light}: End reaches the bottom"
                );
                let again = press(&mut app, &mut frame, egui::Key::PageDown);
                assert_eq!(
                    again, bottom,
                    "{width}x{height} light={light}: Page Down past the bottom stays"
                );
                let top = press(&mut app, &mut frame, egui::Key::Home);
                assert_eq!(
                    top, 0.0,
                    "{width}x{height} light={light}: Home returns to the top"
                );

                assert_eq!(
                    app.picked_rows(&page).cloned(),
                    selection,
                    "{width}x{height} light={light}: scrolling keeps the selection"
                );
                assert_eq!(
                    app.page(),
                    &page,
                    "{width}x{height} light={light}: page scrolling keeps the current page"
                );
                assert_eq!(
                    app.history, history,
                    "{width}x{height} light={light}: page scrolling keeps navigation history"
                );
                assert_eq!(
                    app.now_playing().map(|now| (now.uri, now.playing)),
                    playing,
                    "{width}x{height} light={light}: page scrolling keeps playback unchanged"
                );

                // An open dialog owns the keys.
                app.dialog = Some(Dialog::Shortcuts);
                let offset = press(&mut app, &mut frame, egui::Key::PageDown);
                assert_eq!(
                    offset, 0.0,
                    "{width}x{height} light={light}: a dialog keeps Page Down"
                );
                app.dialog = None;

                // So does the device picker, an Area rather than a Popup.
                app.show_devices = true;
                let offset = press(&mut app, &mut frame, egui::Key::PageDown);
                assert_eq!(
                    offset, 0.0,
                    "{width}x{height} light={light}: the device picker keeps Page Down"
                );
                app.show_devices = false;
                app.backend.shutdown();
            }
        }
    }

    /// #990: the same keys scroll Liked Songs and an album page, the two
    /// other lists the issue names.
    #[test]
    fn page_navigation_scrolls_liked_songs_and_albums() {
        for page in [Page::LikedSongs, Page::Album("alb0".into())] {
            let (ctx, mut app) = accessible_app(&format!("page-navigation-{}", page.encode()));
            app.open(page.clone());
            let scrolled = egui::Id::new(("page-scrolled", page.encode(), false));
            let mut time = 0.0;
            let mut frame = |app: &mut App, events: Vec<egui::Event>| -> f32 {
                time += 1.0 / 60.0;
                let mut output = ctx.run_ui(
                    egui::RawInput {
                        screen_rect: Some(egui::Rect::from_min_size(
                            egui::Pos2::ZERO,
                            egui::vec2(800.0, 600.0),
                        )),
                        time: Some(time),
                        events,
                        ..Default::default()
                    },
                    |ui| app.frame_ui(ui),
                );
                output.textures_delta.clear();
                ctx.data(|data| data.get_temp::<f32>(scrolled))
                    .unwrap_or(0.0)
            };
            for _ in 0..5 {
                frame(&mut app, vec![]);
            }
            frame(
                &mut app,
                vec![keyboard(egui::Key::PageDown, egui::Modifiers::NONE)],
            );
            let mut offset = 0.0;
            for _ in 0..30 {
                offset = frame(&mut app, vec![]);
            }
            assert!(offset > 0.0, "{page:?}: Page Down scrolls the page");
            frame(
                &mut app,
                vec![keyboard(egui::Key::Home, egui::Modifiers::NONE)],
            );
            for _ in 0..30 {
                offset = frame(&mut app, vec![]);
            }
            assert_eq!(offset, 0.0, "{page:?}: Home returns to the top");
            app.backend.shutdown();
        }
    }

    /// Drive By You through accessible button actions, verify owned rows remain
    /// visible, and confirm switching shelves preserves the remembered choice.
    #[test]
    fn by_you_sidebar_filter_can_be_toggled_and_survives_shelf_switches() {
        use egui::accesskit::{Action as AccessibleAction, Role};
        let (ctx, mut app) = accessible_app("by-you");
        app.settings.art_expanded = false;
        accessible_frame(&ctx, &mut app, vec![]);
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        accessible_node(&tree, "Discover Weekly", Role::Button);
        let by_you = accessible_node(&tree, "By You", Role::Button);
        accessible_frame(
            &ctx,
            &mut app,
            vec![accessible_action(by_you, AccessibleAction::Click, None)],
        );
        assert!(app.settings.library_by_you);
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        accessible_node(&tree, "Liked Songs", Role::Button);
        accessible_node(&tree, "Late night focus", Role::Button);
        assert!(
            !tree
                .nodes
                .iter()
                .any(|(_, node)| node.label() == Some("Discover Weekly"))
        );
        // The kinds are checkboxes: ticking Albums keeps the playlists,
        // and By You with them.
        let albums = accessible_node(&tree, "Albums", Role::CheckBox);
        accessible_frame(
            &ctx,
            &mut app,
            vec![accessible_action(albums, AccessibleAction::Click, None)],
        );
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        accessible_node(&tree, "By You", Role::Button);
        // Unticking Playlists leaves the albums alone, without By You.
        let playlists = accessible_node(&tree, "Playlists", Role::CheckBox);
        accessible_frame(
            &ctx,
            &mut app,
            vec![accessible_action(playlists, AccessibleAction::Click, None)],
        );
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        assert!(
            !tree
                .nodes
                .iter()
                .any(|(_, node)| node.label() == Some("By You"))
        );
        let playlists = accessible_node(&tree, "Playlists", Role::CheckBox);
        accessible_frame(
            &ctx,
            &mut app,
            vec![accessible_action(playlists, AccessibleAction::Click, None)],
        );
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        let by_you = accessible_node(&tree, "By You", Role::Button);
        assert!(app.settings.library_by_you);
        accessible_frame(
            &ctx,
            &mut app,
            vec![accessible_action(by_you, AccessibleAction::Click, None)],
        );
        assert!(!app.settings.library_by_you);
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        accessible_node(&tree, "Discover Weekly", Role::Button);
        app.backend.shutdown();
    }

    #[test]
    fn translated_sidebar_keeps_keyboard_navigation_and_accessible_names() {
        use crate::i18n::{Locale, gettext};
        use clap::ValueEnum;
        use egui::accesskit::{Action as AccessibleAction, Role};
        for &locale in Locale::value_variants() {
            let (ctx, mut app) = accessible_app(&format!("translated-sidebar-{locale:?}"));
            app.locale = locale;
            accessible_frame(&ctx, &mut app, vec![]);
            let tree = accessible_frame(&ctx, &mut app, vec![]);
            let albums = accessible_node(&tree, &gettext(locale, "Albums"), Role::CheckBox);
            let artists = accessible_node(&tree, &gettext(locale, "Artists"), Role::CheckBox);
            accessible_node(&tree, &gettext(locale, "Create a playlist"), Role::Button);
            accessible_node(&tree, &gettext(locale, "Albums"), Role::CheckBox);
            accessible_node(&tree, &gettext(locale, "Artists"), Role::CheckBox);
            let liked = accessible_node(&tree, &gettext(locale, "Liked Songs"), Role::Button);
            accessible_frame(
                &ctx,
                &mut app,
                vec![accessible_action(albums, AccessibleAction::Focus, None)],
            );
            let tree = accessible_frame(
                &ctx,
                &mut app,
                vec![keyboard(egui::Key::Tab, egui::Modifiers::NONE)],
            );
            assert_eq!(tree.focus, artists, "Tab order must survive translation");
            accessible_frame(
                &ctx,
                &mut app,
                vec![accessible_action(liked, AccessibleAction::Focus, None)],
            );
            accessible_frame(
                &ctx,
                &mut app,
                vec![keyboard(egui::Key::Enter, egui::Modifiers::NONE)],
            );
            // Enter in the Library's pane opens there; back shows the list.
            assert_eq!(app.library_pane_page(), Some(&Page::LikedSongs));
            app.apply(crate::model::Action::LeaveLibraryPage, &ctx);

            let tree = accessible_frame(&ctx, &mut app, vec![]);
            let library_search =
                accessible_node(&tree, &gettext(locale, "Search Your Library"), Role::Button);
            accessible_frame(
                &ctx,
                &mut app,
                vec![accessible_action(
                    library_search,
                    AccessibleAction::Click,
                    None,
                )],
            );
            let tree = accessible_frame(&ctx, &mut app, vec![]);
            accessible_node(
                &tree,
                &gettext(locale, "Search in Your Library"),
                Role::TextInput,
            );
            app.library.filter = gettext(locale, "Liked Songs").to_uppercase();
            let tree = accessible_frame(&ctx, &mut app, vec![]);
            accessible_node(&tree, &gettext(locale, "Liked Songs"), Role::Button);
            assert!(
                !tree
                    .nodes
                    .iter()
                    .any(|(_, node)| node.label() == Some("Discover Weekly"))
            );
            app.backend.shutdown();
        }
    }

    #[test]
    fn the_waveform_seek_bar_takes_the_thin_bars_place_once_a_song_is_heard() {
        use crate::waveform::Mark;
        use egui::accesskit::Role;
        let (ctx, mut app) = accessible_app("waveform-seek-bar");
        // Chosen, but nothing heard yet: the thin bar stands in.
        app.settings.waveform_seek = true;
        let thin = accessible_frame(&ctx, &mut app, vec![]);
        // Where the seek bar takes the pointer, across and up.
        let seek = |tree: &egui::accesskit::TreeUpdate| {
            let id = accessible_node(tree, "Playback position (%)", Role::Slider);
            let (_, node) = tree.nodes.iter().find(|(node, _)| *node == id).unwrap();
            let bounds = node.bounds().unwrap();
            (bounds.x1 - bounds.x0, bounds.y1 - bounds.y0)
        };
        let (thin_width, thin_height) = seek(&thin);

        let now = app.now_playing().expect("the demo plays a song");
        let recorder = &app.winamp.tap.wave;
        recorder.set_on(true);
        recorder.mark(Mark::Track {
            uri: now.uri.clone(),
            duration_ms: now.duration_ms,
        });
        recorder.mark(Mark::At { position_ms: 0 });
        recorder.record(&vec![0.5; 44_100 * 2], 1.0);
        accessible_frame(&ctx, &mut app, vec![]);
        let wave = accessible_frame(&ctx, &mut app, vec![]);

        assert!(
            app.seek_wave(&now.uri)
                .is_some_and(|wave| wave.bins.iter().any(|bin| bin.heard()))
        );
        // Both take a press over the same room, most of the bar's height,
        // and keep to a third of the room while the waveform is chosen.
        assert_eq!(seek(&wave), (thin_width, thin_height));
        assert!(thin_height >= f64::from(crate::settings::PLAYER_BAR_HEIGHTS.0) * 0.6);

        app.settings.waveform_seek = false;
        accessible_frame(&ctx, &mut app, vec![]);
        let off = accessible_frame(&ctx, &mut app, vec![]);
        let (off_width, off_height) = seek(&off);
        assert_eq!(off_height, thin_height);
        assert!(off_width > thin_width, "the thin bar alone takes all the room");
        app.backend.shutdown();
    }

    /// One frame of the player bar alone in a computer's window.
    #[cfg(feature = "demo")]
    fn bar_frame(
        ctx: &egui::Context,
        app: &mut App,
        events: Vec<egui::Event>,
    ) -> egui::FullOutput {
        let mut output = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(1280.0, 800.0),
                )),
                events,
                ..Default::default()
            },
            |ui| crate::ui::player_bar::show(app, ui),
        );
        output.textures_delta.clear();
        output
    }

    /// Where a control of the bar's last frame stands, by its name.
    #[cfg(feature = "demo")]
    fn bar_bounds(output: &egui::FullOutput, label: &str) -> egui::Rect {
        let tree = output
            .platform_output
            .accesskit_update
            .as_ref()
            .expect("tree");
        let bounds = tree
            .nodes
            .iter()
            .find(|(_, node)| node.label() == Some(label))
            .and_then(|(_, node)| node.bounds())
            .unwrap_or_else(|| panic!("missing {label:?}"));
        egui::Rect::from_min_max(
            egui::pos2(bounds.x0 as f32, bounds.y0 as f32),
            egui::pos2(bounds.x1 as f32, bounds.y1 as f32),
        )
    }

    /// The words the bar's last frame painted.
    #[cfg(feature = "demo")]
    fn bar_texts(output: &egui::FullOutput) -> Vec<String> {
        fn gather(shape: &egui::Shape, texts: &mut Vec<String>) {
            match shape {
                egui::Shape::Text(text) => texts.push(text.galley.text().to_string()),
                egui::Shape::Vec(shapes) => {
                    for shape in shapes {
                        gather(shape, texts);
                    }
                }
                _ => {}
            }
        }
        let mut texts = Vec::new();
        for clipped in &output.shapes {
            gather(&clipped.shape, &mut texts);
        }
        texts
    }

    /// A press a little above or below the seek bar as drawn, or a little
    /// past either end, still seeks, as the thin bar and as the waveform.
    #[cfg(feature = "demo")]
    #[test]
    fn a_press_just_off_the_seek_bar_still_seeks() {
        use crate::waveform::Mark;
        let (ctx, mut app) = accessible_app("seek-grab");
        let seeks = |app: &mut App, at: egui::Pos2| {
            app.actions.clear();
            bar_frame(&ctx, app, pointer_click(at, egui::PointerButton::Primary));
            app.seek_preview = None;
            app.actions
                .iter()
                .find_map(|action| match action {
                    Action::Seek(to) => Some(*to),
                    _ => None,
                })
        };
        for heard in [false, true] {
            if heard {
                let now = app.now_playing().expect("the demo plays a song");
                let recorder = &app.winamp.tap.wave;
                recorder.set_on(true);
                recorder.mark(Mark::Track {
                    uri: now.uri.clone(),
                    duration_ms: now.duration_ms,
                });
                recorder.mark(Mark::At { position_ms: 0 });
                recorder.record(&vec![0.5; 44_100 * 2], 1.0);
            }
            bar_frame(&ctx, &mut app, vec![]);
            let output = bar_frame(&ctx, &mut app, vec![]);
            let grab = bar_bounds(&output, "Playback position (%)");
            let bar = crate::settings::PLAYER_BAR_HEIGHTS.0;
            let middle = grab.center().y;
            assert!((middle - (800.0 - bar / 2.0)).abs() < 1.0, "{grab:?}");
            // The bar keeps its old room, more than either seek bar draws.
            assert!((grab.height() - (bar - 24.0)).abs() < 0.5, "{grab:?}");
            for y in [grab.top() + 1.0, grab.bottom() - 1.0] {
                // A sixth of the bar is clear above and below what is drawn.
                assert!((y - middle).abs() > bar / 3.0, "{y} is off the drawn bar");
                let at = egui::pos2(grab.center().x, y);
                assert!(seeks(&mut app, at).is_some(), "heard {heard}: {at:?}");
            }
            // Just past the start seeks to it, and past the end to it.
            let start = seeks(&mut app, egui::pos2(grab.left() + 2.0, middle));
            assert_eq!(start, Some(0), "heard {heard}");
            let duration = app.now_playing().unwrap().duration_ms;
            let end = seeks(&mut app, egui::pos2(grab.right() - 2.0, middle));
            assert!(end.is_some_and(|end| end + 1 >= duration), "heard {heard}: {end:?}");
        }
        app.backend.shutdown();
    }

    /// While the pointer rests over the seek bar, a small time over it says
    /// where a press there would go; it goes when the pointer does.
    #[cfg(feature = "demo")]
    #[test]
    fn hovering_the_seek_bar_shows_the_time_there() {
        let (ctx, mut app) = accessible_app("seek-hover");
        bar_frame(&ctx, &mut app, vec![]);
        let output = bar_frame(&ctx, &mut app, vec![]);
        let grab = bar_bounds(&output, "Playback position (%)");
        // What is drawn stands 8 points in from either end of the grab.
        let drawn = grab.shrink2(egui::vec2(8.0, 0.0));
        let at = egui::pos2(drawn.left() + drawn.width() * 0.75, grab.center().y);
        let along = ((at.x - drawn.left()) / drawn.width()).clamp(0.0, 1.0);
        let duration = app.now_playing().unwrap().duration_ms;
        let expected = crate::util::format_duration_ms((along * duration as f32) as u32);
        // The a11y bounds are snapped to whole points, so the time read
        // there may be a second either side of the one shown.
        let near = [-1_i64, 0, 1].map(|second| {
            let ms = (i64::from((along * duration as f32) as u32) + second * 1000).max(0);
            crate::util::format_duration_ms(u32::try_from(ms).unwrap_or(0))
        });
        let count = |texts: Vec<String>| texts.iter().filter(|text| near.contains(*text)).count();
        let before = count(bar_texts(&output));

        bar_frame(&ctx, &mut app, vec![egui::Event::PointerMoved(at)]);
        let hovered = bar_frame(&ctx, &mut app, vec![]);
        assert_eq!(count(bar_texts(&hovered)), before + 1, "{expected}");
        assert!(app.actions.iter().all(|action| !matches!(action, Action::Seek(_))));

        bar_frame(&ctx, &mut app, vec![egui::Event::PointerGone]);
        let gone = bar_frame(&ctx, &mut app, vec![]);
        assert_eq!(count(bar_texts(&gone)), before);
        app.backend.shutdown();
    }

    /// While the visualizer moves behind the bar, every group of controls
    /// stands on a soft box of the bar's colour; with it off, at rest, or
    /// the boxes turned off, there are none.
    #[cfg(feature = "demo")]
    #[test]
    fn the_controls_stand_on_boxes_while_the_visualizer_moves() {
        use crate::settings::PlayerBarVis;
        use crate::ui::player_bar::{Group, painted_boxes};
        let (ctx, mut app) = accessible_app("player-bar-boxes");
        app.settings.horizon_glow = false;
        // The thin seek bar, so no veil stands in for its box.
        app.settings.waveform_seek = false;
        apply_flags(&mut app, None, Some("player-bar-spectrum"));
        bar_frame(&ctx, &mut app, vec![]);
        let output = bar_frame(&ctx, &mut app, vec![]);
        let boxes = painted_boxes(&ctx);
        let groups = boxes.iter().map(|(group, _)| *group).collect::<Vec<_>>();
        assert_eq!(
            groups,
            [Group::Transport, Group::Song, Group::Seek, Group::Extras]
        );
        let of = |group: Group| boxes.iter().find(|(g, _)| *g == group).unwrap().1;
        for label in ["Shuffle", "Previous", "Pause", "Next", "Repeat"] {
            let control = bar_bounds(&output, label);
            assert!(of(Group::Transport).contains_rect(control), "{label}");
        }
        let title = app.now_playing().unwrap().title;
        let words = bar_bounds(&output, &title);
        assert!(of(Group::Song).contains(words.center()), "{words:?}");
        let seek = bar_bounds(&output, "Playback position (%)");
        assert!(of(Group::Seek).contains_rect(seek), "{seek:?}");
        for label in ["Volume (%)", "Mute"] {
            let control = bar_bounds(&output, label);
            assert!(of(Group::Extras).contains_rect(control), "{label}");
        }

        // #when the boxes are turned off
        app.settings.player_bar_boxes = false;
        bar_frame(&ctx, &mut app, vec![]);
        assert!(painted_boxes(&ctx).is_empty());
        app.settings.player_bar_boxes = true;

        // #when the visualizer is off
        app.settings.player_bar_vis = PlayerBarVis::Off;
        bar_frame(&ctx, &mut app, vec![]);
        assert!(painted_boxes(&ctx).is_empty());

        // #when the song is paused, and the waveform at rest
        app.settings.player_bar_vis = PlayerBarVis::Waveform;
        bar_frame(&ctx, &mut app, vec![]);
        assert!(!painted_boxes(&ctx).is_empty(), "the waveform moves");
        app.local.playback = crate::player::Playback::Paused;
        bar_frame(&ctx, &mut app, vec![]);
        assert!(painted_boxes(&ctx).is_empty());
        app.backend.shutdown();
    }

    #[test]
    fn translated_player_bar_keeps_control_identity_and_keyboard_actions() {
        use crate::i18n::{Locale, gettext};
        use clap::ValueEnum;
        use egui::accesskit::{Action as AccessibleAction, Role};

        for &locale in Locale::value_variants() {
            let (ctx, mut app) = accessible_app(&format!("translated-player-{locale:?}"));
            accessible_frame(&ctx, &mut app, vec![]);
            let english = accessible_frame(&ctx, &mut app, vec![]);
            let controls = [
                ("Shuffle", Role::CheckBox),
                ("Previous", Role::Button),
                ("Pause", Role::Button),
                ("Next", Role::Button),
                ("Repeat", Role::Button),
                ("Playback position (%)", Role::Slider),
                ("Volume (%)", Role::Slider),
                ("Mute", Role::Button),
                ("Connect to a device", Role::Button),
                ("Queue", Role::CheckBox),
                ("Lyrics", Role::CheckBox),
            ];
            let ids: Vec<_> = controls
                .iter()
                .map(|(source, role)| accessible_node(&english, source, *role))
                .collect();
            let pause = accessible_node(&english, "Pause", Role::Button);
            accessible_frame(
                &ctx,
                &mut app,
                vec![accessible_action(pause, AccessibleAction::Focus, None)],
            );
            app.locale = locale;
            let translated = accessible_frame(&ctx, &mut app, vec![]);
            assert_eq!(translated.focus, pause, "translation must retain focus");
            for ((source, role), id) in controls.iter().zip(ids) {
                // German names Previous and Back alike, and Back stands over
                // the Library too since round 177: any of the same name.
                let label = gettext(locale, source);
                assert!(
                    translated.nodes.iter().any(|(node_id, node)| *node_id == id
                        && node.label() == Some(label.as_ref())
                        && node.role() == *role),
                    "translation must retain the {source} control"
                );
            }

            // A reported pause uses the same control with its new label.
            // Offline demo requests have no backend acknowledgment, so a
            // requested remote pause would keep the pending spinner visible.
            app.remote.as_mut().unwrap().state.is_playing = false;
            let tree = accessible_frame(&ctx, &mut app, vec![]);
            assert_eq!(
                accessible_node(&tree, &gettext(locale, "Play"), Role::Button),
                pause
            );
            app.remote.as_mut().unwrap().state.is_playing = true;
            let tree = accessible_frame(&ctx, &mut app, vec![]);
            let volume = accessible_node(&tree, &gettext(locale, "Volume (%)"), Role::Slider);
            let before = app.now_playing().unwrap().volume_percent;
            accessible_frame(
                &ctx,
                &mut app,
                vec![accessible_action(volume, AccessibleAction::Focus, None)],
            );
            accessible_frame(
                &ctx,
                &mut app,
                vec![keyboard(egui::Key::ArrowRight, egui::Modifiers::NONE)],
            );
            assert_eq!(app.now_playing().unwrap().volume_percent, before + 5);
            accessible_frame(
                &ctx,
                &mut app,
                vec![accessible_action(pause, AccessibleAction::Focus, None)],
            );
            accessible_frame(
                &ctx,
                &mut app,
                vec![keyboard(egui::Key::Space, egui::Modifiers::NONE)],
            );
            assert!(!app.believed_playing());
            app.backend.shutdown();
        }
    }

    #[test]
    fn translated_player_bar_labels_follow_control_state_and_empty_playback() {
        use crate::i18n::{Locale, gettext};
        use clap::ValueEnum;
        use egui::accesskit::{Action as AccessibleAction, Role};

        for &locale in Locale::value_variants() {
            let (ctx, mut app) = accessible_app(&format!("translated-player-state-{locale:?}"));
            app.locale = locale;
            accessible_frame(&ctx, &mut app, vec![]);
            for (source, next) in [
                ("Repeat", "Repeat one"),
                ("Repeat one", "Repeat off"),
                ("Repeat off", "Repeat"),
                ("Mute", "Unmute"),
                ("Unmute", "Mute"),
            ] {
                let tree = accessible_frame(&ctx, &mut app, vec![]);
                let button = accessible_node(&tree, &gettext(locale, source), Role::Button);
                accessible_frame(
                    &ctx,
                    &mut app,
                    vec![accessible_action(button, AccessibleAction::Click, None)],
                );
                let tree = accessible_frame(&ctx, &mut app, vec![]);
                accessible_node(&tree, &gettext(locale, next), Role::Button);
            }
            // A liked song's heart opens a checklist where unchecking Liked
            // Songs and choosing Done unlikes it; the heart then likes it at
            // once (#792).
            let click = |ctx: &egui::Context, app: &mut App, label: &'static str| {
                let tree = accessible_frame(ctx, app, vec![]);
                let button = accessible_node(&tree, &gettext(locale, label), Role::Button);
                accessible_frame(
                    ctx,
                    app,
                    vec![accessible_action(button, AccessibleAction::Click, None)],
                );
                // A menu's first frame only measures it.
                accessible_frame(ctx, app, vec![]);
            };
            let now = app.now_playing().unwrap().uri;
            assert_eq!(app.is_saved(&now), Some(true));
            click(&ctx, &mut app, "Add to playlist");
            let tree = accessible_frame(&ctx, &mut app, vec![]);
            accessible_node(&tree, &gettext(locale, "Filter playlists"), Role::TextInput);
            assert_eq!(app.is_saved(&now), Some(true), "opening it keeps the like");
            let liked = accessible_node(&tree, &gettext(locale, "Liked Songs"), Role::CheckBox);
            accessible_frame(
                &ctx,
                &mut app,
                vec![accessible_action(liked, AccessibleAction::Click, None)],
            );
            assert_eq!(app.is_saved(&now), Some(true), "a check waits for Done");
            click(&ctx, &mut app, "Done");
            assert_eq!(app.is_saved(&now), Some(false));
            click(&ctx, &mut app, "Save to Liked Songs");
            assert_eq!(app.is_saved(&now), Some(true));
            let tree = accessible_frame(&ctx, &mut app, vec![]);
            assert!(
                !tree.nodes.iter().any(|(_, node)| {
                    node.label() == Some(gettext(locale, "Filter playlists").as_ref())
                }),
                "liking a song does not open the menu"
            );

            app.remote = None;
            assert!(app.now_playing().is_none());
            let render = |app: &mut App, ui: &mut egui::Ui| crate::ui::player_bar::show(app, ui);
            view_frame(&ctx, &mut app, vec![], render);
            let painted = view_frame(&ctx, &mut app, vec![], render);
            for source in ["Nothing playing", "Pick a song, album, or playlist"] {
                assert!(
                    painted
                        .iter()
                        .any(|(text, _)| text == &gettext(locale, source)),
                    "missing translated empty playback label: {source}"
                );
            }
            app.backend.shutdown();
        }
    }

    #[test]
    fn translated_queue_controls_preserve_manual_and_context_rows() {
        use crate::i18n::{Locale, gettext};
        use clap::ValueEnum;
        use egui::accesskit::{Action as AccessibleAction, Role};

        for &locale in Locale::value_variants() {
            let (ctx, mut app) = accessible_app(&format!("translated-queue-{locale:?}"));
            app.locale = locale;
            app.show_queue_panel = true;
            app.local_ready = true;
            app.local.track = Some(crate::player::LocalTrack {
                uri: app.now_playing().unwrap().uri,
                ..Default::default()
            });
            app.local.playback = crate::player::Playback::Paused;
            let rows = app.queue.get().unwrap().queue.clone();
            app.manual_queue = rows[..2]
                .iter()
                .map(|item| item.uri().to_string())
                .collect();
            let saved_uris = app.queue_playlist_uris();
            accessible_frame(&ctx, &mut app, vec![]);
            let tree = accessible_frame(&ctx, &mut app, vec![]);
            let save = accessible_node(&tree, &gettext(locale, "Save as a playlist"), Role::Button);
            accessible_frame(
                &ctx,
                &mut app,
                vec![accessible_action(save, AccessibleAction::Click, None)],
            );
            let Some(Dialog::CreatePlaylist {
                name,
                public,
                add_uris,
                ..
            }) = &app.dialog
            else {
                panic!("saving the translated queue must open the existing playlist dialog");
            };
            assert_eq!(name, &app.queue_playlist_name());
            assert!(!public);
            assert_eq!(add_uris, &saved_uris);
            app.dialog = None;
            let tree = accessible_frame(&ctx, &mut app, vec![]);
            let clear = accessible_node(&tree, &gettext(locale, "Clear queue"), Role::Button);
            accessible_frame(
                &ctx,
                &mut app,
                vec![accessible_action(clear, AccessibleAction::Click, None)],
            );
            assert!(app.manual_queue.is_empty());
            assert_eq!(app.queue.get().unwrap().queue, rows[2..]);
            let tree = accessible_frame(&ctx, &mut app, vec![]);
            let recent = accessible_node(&tree, &gettext(locale, "Recent"), Role::Button);
            accessible_frame(
                &ctx,
                &mut app,
                vec![accessible_action(recent, AccessibleAction::Click, None)],
            );
            assert_eq!(app.queue_tab, QueueTab::Recents);
            let tree = accessible_frame(&ctx, &mut app, vec![]);
            let close = accessible_node(&tree, &gettext(locale, "Close"), Role::Button);
            accessible_frame(
                &ctx,
                &mut app,
                vec![accessible_action(close, AccessibleAction::Click, None)],
            );
            assert!(!app.show_queue_panel);
            app.backend.shutdown();
        }
    }

    #[test]
    fn translated_lyrics_controls_keep_follow_retry_and_fullscreen_actions() {
        use crate::i18n::{Locale, gettext, pgettext};
        use clap::ValueEnum;
        use egui::accesskit::{Action as AccessibleAction, Role};

        for &locale in Locale::value_variants() {
            let (ctx, mut app) = accessible_app(&format!("translated-lyrics-{locale:?}"));
            app.locale = locale;
            app.show_lyrics_panel = true;
            app.lyrics_uri = app.now_playing().map(|now| now.uri);
            app.lyrics = Loadable::Loaded(Some(sample_lyrics()));
            app.lyrics_following = false;
            accessible_frame(&ctx, &mut app, vec![]);
            let tree = accessible_frame(&ctx, &mut app, vec![]);
            let follow =
                accessible_node(&tree, &pgettext(locale, "lyrics", "Follow"), Role::Button);
            accessible_frame(
                &ctx,
                &mut app,
                vec![accessible_action(follow, AccessibleAction::Click, None)],
            );
            assert!(app.lyrics_following);
            let tree = accessible_frame(&ctx, &mut app, vec![]);
            let expand =
                accessible_node(&tree, &gettext(locale, "Full screen lyrics"), Role::Button);
            accessible_frame(
                &ctx,
                &mut app,
                vec![accessible_action(expand, AccessibleAction::Click, None)],
            );
            assert!(app.lyrics_fullscreen.is_some());
            app.lyrics_following = false;
            let tree = accessible_frame(&ctx, &mut app, vec![]);
            let follow =
                accessible_node(&tree, &pgettext(locale, "lyrics", "Follow"), Role::Button);
            accessible_frame(
                &ctx,
                &mut app,
                vec![accessible_action(follow, AccessibleAction::Click, None)],
            );
            assert!(app.lyrics_following);
            let tree = accessible_frame(&ctx, &mut app, vec![]);
            let leave = accessible_node(
                &tree,
                &gettext(locale, "Leave full screen (Esc)"),
                Role::Button,
            );
            accessible_frame(
                &ctx,
                &mut app,
                vec![accessible_action(leave, AccessibleAction::Click, None)],
            );
            assert!(app.lyrics_fullscreen.is_none());
            for fullscreen in [false, true] {
                app.lyrics_fullscreen = fullscreen.then_some(false);
                app.lyrics = Loadable::Failed("fixture failure".into());
                let tree = accessible_frame(&ctx, &mut app, vec![]);
                let retry = accessible_node(&tree, &gettext(locale, "Try again"), Role::Button);
                accessible_frame(
                    &ctx,
                    &mut app,
                    vec![accessible_action(retry, AccessibleAction::Click, None)],
                );
                // Offline retries finish without contacting a lyrics provider.
                assert!(matches!(app.lyrics, Loadable::Loaded(None)));
            }
            app.lyrics_fullscreen = None;
            let tree = accessible_frame(&ctx, &mut app, vec![]);
            let close = accessible_node(&tree, &gettext(locale, "Close"), Role::Button);
            accessible_frame(
                &ctx,
                &mut app,
                vec![accessible_action(close, AccessibleAction::Click, None)],
            );
            assert!(!app.show_lyrics_panel);
            app.backend.shutdown();
        }
    }

    #[test]
    fn translated_panel_states_keep_original_lyrics_and_failure_details() {
        use crate::i18n::{Locale, gettext};
        use clap::ValueEnum;
        for &locale in Locale::value_variants() {
            let (ctx, mut app) = accessible_app(&format!("translated-panel-states-{locale:?}"));
            app.locale = locale;
            app.show_lyrics_panel = true;
            app.lyrics_uri = app.now_playing().map(|now| now.uri);
            for fullscreen in [false, true] {
                app.lyrics_fullscreen = fullscreen.then_some(false);
                let view = |app: &mut App, ui: &mut egui::Ui| app.frame_ui(ui);
                let mut instrumental = sample_lyrics();
                instrumental.instrumental = true;
                for (state, messages) in [
                    (
                        Loadable::Loading,
                        vec![gettext(locale, "Loading…").into_owned()],
                    ),
                    (
                        Loadable::Failed("fixture {count} 42".into()),
                        vec![
                            gettext(locale, "Couldn't fetch the lyrics: {error}")
                                .replace("{error}", "fixture {count} 42"),
                        ],
                    ),
                    (
                        Loadable::Loaded(None),
                        vec![
                            gettext(locale, "No lyrics").into_owned(),
                            gettext(locale, "No lyrics found for this track.").into_owned(),
                        ],
                    ),
                    (
                        Loadable::Loaded(Some(instrumental)),
                        vec![
                            gettext(locale, "Instrumental").into_owned(),
                            gettext(locale, "No timed lyrics for this track.").into_owned(),
                        ],
                    ),
                    (
                        Loadable::Loaded(Some(sample_lyrics())),
                        vec![sample_lyrics().lines[0].text.clone()],
                    ),
                ] {
                    app.lyrics = state;
                    app.lyrics_following = false;
                    view_frame(&ctx, &mut app, vec![], view);
                    let painted = view_frame(&ctx, &mut app, vec![], view);
                    for message in messages {
                        assert!(
                            painted.iter().any(|(text, _)| text == &message),
                            "{locale:?}: missing {message}"
                        );
                    }
                }
            }
            for (state, messages) in [
                (
                    Loadable::Loading,
                    vec![gettext(locale, "Loading…").into_owned()],
                ),
                (
                    Loadable::Failed("fixture {count} 42".into()),
                    vec![
                        "fixture {count} 42".into(),
                        gettext(locale, "Retry").into_owned(),
                    ],
                ),
                (
                    Loadable::Loaded(Queue::default()),
                    vec![
                        gettext(locale, "Nothing queued").into_owned(),
                        gettext(locale, "Queued songs appear here.").into_owned(),
                    ],
                ),
            ] {
                app.queue = state;
                view_frame(&ctx, &mut app, vec![], crate::ui::queue::page);
                let painted = view_frame(&ctx, &mut app, vec![], crate::ui::queue::page);
                for message in messages {
                    assert!(
                        painted.iter().any(|(text, _)| text == &message),
                        "{locale:?}: missing {message}"
                    );
                }
            }
            app.queue_tab = QueueTab::Recents;
            app.recents.items.clear();
            app.recents_view = std::sync::Arc::from([]);
            app.recents.loaded_once = true;
            app.recents.complete = true;
            for (loading, error, sources) in [
                (
                    false,
                    None,
                    vec!["No recent plays", "Played songs appear here."],
                ),
                (true, None, vec!["Loading…"]),
                (false, Some("fixture failure".into()), vec!["Retry"]),
            ] {
                app.recents.loading = loading;
                app.recents.error = error;
                view_frame(&ctx, &mut app, vec![], crate::ui::queue::side_panel);
                let painted = view_frame(&ctx, &mut app, vec![], crate::ui::queue::side_panel);
                for source in sources {
                    assert!(
                        painted
                            .iter()
                            .any(|(text, _)| text == &gettext(locale, source))
                    );
                }
                if app.recents.error.is_some() {
                    let retry = painted
                        .iter()
                        .find(|(text, _)| text == &gettext(locale, "Retry"))
                        .unwrap()
                        .1
                        .center();
                    app.actions.clear();
                    view_frame(
                        &ctx,
                        &mut app,
                        pointer_click(retry, egui::PointerButton::Primary),
                        crate::ui::queue::side_panel,
                    );
                    assert!(
                        app.actions
                            .iter()
                            .any(|action| matches!(action, crate::model::Action::ReloadRecents))
                    );
                }
            }
            app.backend.shutdown();
        }
    }

    #[test]
    fn library_sort_menu_preserves_saved_order_and_keyboard_activation() {
        use crate::settings::{LibraryShelf, LibrarySort};
        use egui::accesskit::{Action as AccessibleAction, Role};
        let (ctx, mut app) = accessible_app("library-sort");
        app.settings.sidebar_order =
            vec!["spotify:playlist:pl4".into(), "spotify:playlist:pl1".into()];
        let saved = app.settings.sidebar_order.clone();
        accessible_frame(&ctx, &mut app, vec![]);
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        let sort = accessible_node(&tree, "Sirensong custom order", Role::Button);
        accessible_frame(
            &ctx,
            &mut app,
            vec![accessible_action(sort, AccessibleAction::Click, None)],
        );
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        assert!(
            !tree
                .nodes
                .iter()
                .any(|(_, node)| node.label() == Some("Recently added"))
        );
        let name = accessible_node(&tree, "Name", Role::Button);
        accessible_frame(
            &ctx,
            &mut app,
            vec![accessible_action(name, AccessibleAction::Focus, None)],
        );
        accessible_frame(
            &ctx,
            &mut app,
            vec![keyboard(egui::Key::Enter, egui::Modifiers::NONE)],
        );
        assert_eq!(
            app.settings.library_sort.get(&LibraryShelf::Playlists),
            Some(&LibrarySort::Name)
        );
        assert_eq!(app.settings.sidebar_order, saved);
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        let sort = accessible_node(&tree, "Name", Role::Button);
        accessible_frame(
            &ctx,
            &mut app,
            vec![accessible_action(sort, AccessibleAction::Click, None)],
        );
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        let local = accessible_node(&tree, "Sirensong custom order", Role::Button);
        accessible_frame(
            &ctx,
            &mut app,
            vec![accessible_action(local, AccessibleAction::Click, None)],
        );
        assert_eq!(
            app.settings.library_sort.get(&LibraryShelf::Playlists),
            Some(&LibrarySort::Local)
        );
        assert_eq!(app.settings.sidebar_order, saved);
        let restored: Settings =
            serde_json::from_str(&serde_json::to_string(&app.settings).unwrap()).unwrap();
        assert_eq!(restored.library_sort, app.settings.library_sort);
        assert_eq!(restored.sidebar_order, saved);
        app.backend.shutdown();
    }

    /// Home's podcast shelf uses the ordinary cards, leaves out audiobooks
    /// and shows no longer saved, and is not drawn at all when empty.
    #[test]
    fn the_home_podcast_shelf_shows_saved_podcasts_only() {
        let (ctx, mut app) = accessible_app("home-podcasts");
        let view = crate::ui::home::show;
        view_frame(&ctx, &mut app, vec![], view);
        let painted = view_frame(&ctx, &mut app, vec![], view);
        let has = |painted: &[(String, egui::Rect)], wanted: &str| {
            painted.iter().any(|(text, _)| text == wanted)
        };
        assert!(has(&painted, "Your podcasts"));
        assert!(has(&painted, "20 min left • Rework"));
        assert!(has(&painted, "New • Song Exploder"));

        let rework = app.home.podcasts[0].0.uri.clone();
        app.audiobook_shows.insert(rework);
        let exploder = app.home.podcasts[1].0.uri.clone();
        app.saved.insert(exploder, false);
        let painted = view_frame(&ctx, &mut app, vec![], view);
        assert!(!has(&painted, "20 min left • Rework"));
        assert!(!has(&painted, "New • Song Exploder"));
        assert!(has(&painted, "43 min left • Darknet Diaries"));

        app.home.podcasts.clear();
        let painted = view_frame(&ctx, &mut app, vec![], view);
        assert!(!has(&painted, "Your podcasts"));
        assert!(has(&painted, "Your top artists"));
        app.backend.shutdown();
    }

    /// The Home card's Play continues from the place that card shows, even
    /// when another loaded copy of the episode, here in saved episodes,
    /// still holds an older place.
    #[test]
    fn a_home_podcast_card_resumes_from_the_place_it_shows() {
        let (ctx, mut app) = accessible_app("home-podcast-resume");
        let card = app.home.podcasts[0].1[0].clone();
        assert_eq!(card.resume_ms(), Some(1_200_000));
        let mut stale = card.clone();
        stale.resume_point = Some(ResumePoint {
            fully_played: false,
            resume_position_ms: 600_000,
        });
        app.library.episodes.items.push(SavedEpisode {
            episode: stale,
            ..SavedEpisode::default()
        });
        let frame = |ctx: &egui::Context, app: &mut App, events| {
            let mut output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(1280.0, 2200.0),
                    )),
                    events,
                    ..Default::default()
                },
                |ui| crate::ui::home::show(app, ui),
            );
            output.textures_delta.clear();
            output
        };
        let painted = view_frame(&ctx, &mut app, vec![], crate::ui::home::show);
        let left = painted
            .iter()
            .find(|(text, _)| text == "20 min left • Rework")
            .map(|(_, rect)| rect.center())
            .expect("the started episode's card");
        frame(&ctx, &mut app, vec![egui::Event::PointerMoved(left)]);
        let tree = frame(&ctx, &mut app, vec![egui::Event::PointerMoved(left)])
            .platform_output
            .accesskit_update
            .unwrap();
        let play = tree
            .nodes
            .iter()
            .filter(|(_, node)| node.label() == Some("Play"))
            .filter_map(|(_, node)| node.bounds())
            .map(|bounds| {
                egui::pos2(
                    ((bounds.x0 + bounds.x1) / 2.0) as f32,
                    ((bounds.y0 + bounds.y1) / 2.0) as f32,
                )
            })
            // The hovered card's button sits on its cover, just above the text.
            .filter(|center| center.y < left.y && left.distance(*center) < 250.0)
            .min_by(|a, b| left.distance(*a).total_cmp(&left.distance(*b)))
            .expect("the card's Play button on hover");
        app.actions.clear();
        frame(
            &ctx,
            &mut app,
            vec![
                egui::Event::PointerMoved(play),
                egui::Event::PointerButton {
                    pos: play,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: egui::Modifiers::NONE,
                },
                egui::Event::PointerButton {
                    pos: play,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
        assert!(
            app.actions.iter().any(|action| matches!(
                action,
                Action::PlayEpisode { uri, resume_ms: Some(1_200_000) } if *uri == card.uri
            )),
            "{:?}",
            app.actions
        );
        app.backend.shutdown();
    }

    /// On the Settings page the top bar's box searches the settings, and the
    /// page shows no box of its own; turned off, both are as before.
    #[test]
    fn the_top_bar_searches_settings_on_their_page() {
        let (ctx, mut app) = accessible_app("topbar-settings-search");
        app.open(Page::Settings);
        let view = |app: &mut App, ui: &mut egui::Ui| {
            crate::ui::topbar::show(app, ui);
            crate::ui::settings::show(app, ui);
        };
        view_frame(&ctx, &mut app, vec![], view);
        let painted = view_frame(&ctx, &mut app, vec![], view);
        let count = |painted: &[(String, egui::Rect)], text: &str| {
            painted.iter().filter(|(shown, _)| shown == text).count()
        };
        assert_eq!(count(&painted, "Search settings"), 1);
        // The demo's Spotify search, "Bonobo", is not in the box.
        assert_eq!(count(&painted, "Bonobo"), 0);
        app.settings.settings_search_in_topbar = false;
        let painted = view_frame(&ctx, &mut app, vec![], view);
        assert_eq!(count(&painted, "Search settings"), 1, "the page's own box");
        assert_eq!(count(&painted, "Bonobo"), 1, "the Spotify search is back");
        app.backend.shutdown();

        // Typing in the top bar's box filters the settings and leaves the
        // Spotify search as it was.
        use egui::accesskit::{Action as AccessibleAction, Role};
        let (ctx, mut app) = accessible_app("topbar-settings-typing");
        app.open(Page::Settings);
        accessible_frame(&ctx, &mut app, vec![]);
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        let fields: Vec<_> = tree
            .nodes
            .iter()
            .filter(|(_, node)| {
                node.role() == Role::TextInput && node.label() == Some("Search settings")
            })
            .collect();
        assert_eq!(fields.len(), 1, "one box searches the settings");
        let field = fields[0].0;
        let spotify_search = app.search.query.clone();
        accessible_frame(
            &ctx,
            &mut app,
            vec![accessible_action(field, AccessibleAction::Focus, None)],
        );
        accessible_frame(&ctx, &mut app, vec![egui::Event::Text("volume".into())]);
        assert_eq!(settings_filter(&ctx), "volume");
        assert_eq!(app.search.query, spotify_search);
        assert_eq!(app.page(), &Page::Settings, "typing stays on Settings");
        // The search shortcut focuses the settings box and stays on Settings.
        app.apply(Action::FocusSearch, &ctx);
        assert_eq!(app.page(), &Page::Settings);
        accessible_frame(&ctx, &mut app, vec![]);
        assert!(
            !app.search.focus_requested,
            "the settings box took the focus"
        );
        app.settings.settings_search_in_topbar = false;
        app.apply(Action::FocusSearch, &ctx);
        assert_eq!(
            app.page(),
            &Page::Search,
            "off, the shortcut searches Spotify"
        );
        app.backend.shutdown();
    }

    /// Local Files lists the songs found on this computer by their plain
    /// names, and a double click plays the list from that song.
    #[cfg(feature = "demo")]
    #[test]
    fn local_files_page_lists_and_plays_the_songs_found() {
        let (ctx, mut app) = accessible_app("local-files-page");
        apply_flags(&mut app, Some("local-files"), Some("local-files"));
        let view = crate::ui::collection::local_files;
        view_frame(&ctx, &mut app, vec![], view);
        let painted = view_frame(&ctx, &mut app, vec![], view);
        assert!(painted.iter().any(|(text, _)| text == "Local Files"));
        assert!(
            !painted.iter().any(|(text, _)| text.contains('+')),
            "names are plain"
        );
        let song = sidebar_text(&painted, "Song 0").center();
        app.actions.clear();
        let [first, second] = double_click(song);
        view_frame(&ctx, &mut app, first, view);
        view_frame(&ctx, &mut app, second, view);
        let played = app.actions.iter().find_map(|action| match action {
            Action::PlayFromRow {
                context: RowContext::Uris(uris),
                uri,
                ..
            } => Some((uris.len(), uri.clone())),
            _ => None,
        });
        assert_eq!(
            played,
            Some((128, "spotify:local:Demo:Demo:Song+0:180".to_string()))
        );
        app.backend.shutdown();
    }

    /// With several kinds ticked, the order menu offers the orders they all
    /// take and whether to keep each kind together or mix them; Spotify's
    /// own order stays with playlists alone.
    #[test]
    fn several_library_kinds_share_one_order_menu() {
        let (ctx, mut app) = accessible_app("library-mixed-menu");
        // Wide enough for the kinds to be named in words.
        app.settings.sidebar_width = 420.0;
        let view = crate::ui::sidebar::show;
        view_frame(&ctx, &mut app, vec![], view);
        let painted = view_frame(&ctx, &mut app, vec![], view);
        let albums = sidebar_text(&painted, "Albums").center();
        view_frame(
            &ctx,
            &mut app,
            pointer_click(albums, egui::PointerButton::Primary),
            view,
        );
        // The ticked kinds are kept with the settings, as the app does
        // after the frame.
        for action in std::mem::take(&mut app.actions) {
            app.apply(action, &ctx);
        }
        for _ in 0..30 {
            view_frame(&ctx, &mut app, vec![], view);
        }
        let painted = view_frame(&ctx, &mut app, vec![], view);
        let order = sidebar_text(&painted, "Recently played").center();
        view_frame(
            &ctx,
            &mut app,
            pointer_click(order, egui::PointerButton::Primary),
            view,
        );
        let menu = view_frame(&ctx, &mut app, vec![], view);
        let offered = |label: &str| menu.iter().any(|(text, _)| text == label);
        assert!(offered("Name") && offered("Group by kind") && offered("Mix together"));
        assert!(!offered("Spotify custom order") && !offered("Recently added"));
        app.actions.clear();
        let mix = sidebar_text(&menu, "Mix together").center();
        view_frame(
            &ctx,
            &mut app,
            pointer_click(mix, egui::PointerButton::Primary),
            view,
        );
        assert!(
            app.actions
                .iter()
                .any(|action| matches!(action, Action::SetLibraryGroupKinds(false)))
        );
        app.backend.shutdown();
    }

    /// Spotify lists audiobooks among saved shows, but librespot can't play
    /// them, so the Podcasts shelf leaves out any show marked as one.
    #[test]
    fn the_podcasts_shelf_leaves_out_audiobooks() {
        let (ctx, mut app) = accessible_app("library-podcasts-audiobooks");
        // Wide enough for the kinds to be named in words.
        app.settings.sidebar_width = 420.0;
        let view = crate::ui::sidebar::show;
        view_frame(&ctx, &mut app, vec![], view);
        let painted = view_frame(&ctx, &mut app, vec![], view);
        let chip = painted
            .iter()
            .find(|(text, _)| text == "Podcasts")
            .unwrap()
            .1
            .center();
        view_frame(
            &ctx,
            &mut app,
            pointer_click(chip, egui::PointerButton::Primary),
            view,
        );
        // The ticked kinds are kept with the settings after the frame.
        for action in std::mem::take(&mut app.actions) {
            if matches!(action, Action::SetLibraryKinds(_)) {
                app.apply(action, &ctx);
            }
        }
        let shows: Vec<(String, String)> = app
            .library
            .shows
            .items
            .iter()
            .map(|saved| (saved.show.uri.clone(), saved.show.name.clone()))
            .collect();
        assert!(shows.len() >= 2, "the demo library saves several shows");
        let painted = view_frame(&ctx, &mut app, vec![], view);
        assert!(painted.iter().any(|(text, _)| *text == shows[0].1));

        app.audiobook_shows.insert(shows[0].0.clone());
        let painted = view_frame(&ctx, &mut app, vec![], view);
        assert!(!painted.iter().any(|(text, _)| *text == shows[0].1));
        assert!(painted.iter().any(|(text, _)| *text == shows[1].1));
        app.backend.shutdown();
    }

    /// The sidebar's screen-reader tree and the words it paints, after two
    /// frames in a window of `size`.
    fn sidebar_frame(
        ctx: &egui::Context,
        app: &mut App,
        size: egui::Vec2,
        events: Vec<egui::Event>,
    ) -> (egui::accesskit::TreeUpdate, Vec<String>) {
        fn texts(shape: &egui::epaint::Shape, x: f32, out: &mut Vec<String>) {
            match shape {
                egui::epaint::Shape::Text(text) if text.pos.x < x => {
                    out.push(text.galley.job.text.clone())
                }
                egui::epaint::Shape::Vec(shapes) => {
                    shapes.iter().for_each(|shape| texts(shape, x, out))
                }
                _ => {}
            }
        }
        let mut last = None;
        for events in [events, Vec::new()] {
            let mut output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
                    events,
                    ..Default::default()
                },
                |ui| app.frame_ui(ui),
            );
            output.textures_delta.clear();
            last = Some(output);
        }
        let output = last.unwrap();
        let mut painted = Vec::new();
        let edge = app.settings.sidebar_width;
        output
            .shapes
            .iter()
            .for_each(|shape| texts(&shape.shape, edge, &mut painted));
        (output.platform_output.accesskit_update.unwrap(), painted)
    }

    /// The kinds, the order and By You show their icons and names in the
    /// default sidebar, and their icons alone in one narrower than 300
    /// points. Each keeps its name for screen readers and still works.
    #[test]
    fn a_narrow_sidebar_shows_its_filters_as_icons() {
        use egui::accesskit::{Action as AccessibleAction, Role};
        let (ctx, mut app) = accessible_app("sidebar-icons");
        let size = egui::vec2(1280.0, 800.0);
        let words = ["Playlists", "Albums", "Artists", "Podcasts", "By You"];

        assert_eq!(app.settings.sidebar_width, 320.0, "the default width");
        let (_, painted) = sidebar_frame(&ctx, &mut app, size, vec![]);
        for word in words.into_iter().chain(["Recently played"]) {
            assert!(
                painted.iter().any(|text| text == word),
                "{word}: {painted:?}"
            );
        }

        app.settings.sidebar_width = crate::ui::SIDEBAR_MIN_WIDTH;
        let (tree, painted) = sidebar_frame(&ctx, &mut app, size, vec![]);
        for word in words.into_iter().chain(["Recently played"]) {
            assert!(
                !painted.iter().any(|text| text == word),
                "{word}: {painted:?}"
            );
        }
        for kind in &words[..4] {
            accessible_node(&tree, kind, Role::CheckBox);
        }
        accessible_node(&tree, "Recently played", Role::Button);
        let artists = accessible_node(&tree, "Artists", Role::CheckBox);
        sidebar_frame(
            &ctx,
            &mut app,
            size,
            vec![accessible_action(artists, AccessibleAction::Click, None)],
        );
        assert!(
            app.settings
                .library_kinds
                .contains(&crate::settings::LibraryShelf::Artists),
            "{:?}",
            app.settings.library_kinds
        );
        app.apply(Action::SetLibraryKinds(Vec::new()), &ctx);
        let (tree, _) = sidebar_frame(&ctx, &mut app, size, vec![]);
        let by_you = accessible_node(&tree, "By You", Role::Button);
        sidebar_frame(
            &ctx,
            &mut app,
            size,
            vec![accessible_action(by_you, AccessibleAction::Click, None)],
        );
        assert!(app.settings.library_by_you);
        app.backend.shutdown();
    }

    /// The top bar spans the window: the Library, the page and the panels all
    /// start under it, Back is in its corner with Forward beside it, then the
    /// search, and the sidebar has no Home or Search of its own. Home is in
    /// the account menu.
    #[test]
    fn the_top_bar_spans_the_window_with_back_in_its_corner() {
        use egui::accesskit::{Action as AccessibleAction, Role};
        for (sidebar, queue) in [(true, false), (true, true), (false, true)] {
            let (ctx, mut app) = accessible_app(&format!("top-bar-{sidebar}-{queue}"));
            app.settings.sidebar_visible = sidebar;
            app.show_queue_panel = queue;
            accessible_frame(&ctx, &mut app, vec![]);
            let tree = accessible_frame(&ctx, &mut app, vec![]);
            let panel = |id: &str| {
                egui::PanelState::load(&ctx, egui::Id::new(id)).map(|state| state.outer_rect)
            };
            let bar = panel("top-bar").expect("the bar is drawn");
            // The bar's own control: pane 1's row over the page has a Back
            // and a Forward too.
            let at = |label: &str, role: Role| {
                tree.nodes
                    .iter()
                    .filter(|(_, node)| node.label() == Some(label) && node.role() == role)
                    .filter_map(|(_, node)| node.bounds())
                    .find(|bounds| bounds.y1 <= f64::from(bar.bottom()))
                    .unwrap_or_else(|| panic!("no {label:?} in the top bar"))
            };
            assert_eq!((bar.left(), bar.right()), (0.0, 1280.0), "the whole window");
            assert_eq!(bar.top(), 0.0);
            for (id, open) in [("sidebar", sidebar), ("queue-panel", queue)] {
                if open {
                    assert_eq!(panel(id).unwrap().top(), bar.bottom(), "{id}");
                }
            }
            let back = at("Back", Role::Button);
            let forward = at("Forward", Role::Button);
            let settings = at("Settings", Role::Button);
            assert!(back.x0 <= 16.0 && back.y1 <= f64::from(bar.bottom()));
            // Refresh stands between them (round 177).
            let refresh = tree
                .nodes
                .iter()
                .filter(|(_, node)| {
                    node.role() == Role::Button
                        && node
                            .label()
                            .is_some_and(|label| label.starts_with("Refresh everything"))
                })
                .filter_map(|(_, node)| node.bounds())
                .find(|bounds| bounds.y1 <= f64::from(bar.bottom()))
                .expect("Refresh in the top bar");
            assert!(refresh.x0 >= back.x1 && forward.x0 >= refresh.x1);
            assert!(forward.x0 - back.x1 < 60.0);
            assert!(settings.x0 > f64::from(bar.center().x));
            for gone in ["Home", "Search"] {
                assert!(
                    !tree
                        .nodes
                        .iter()
                        .any(|(_, node)| node.role() == Role::Button && node.label() == Some(gone)),
                    "{gone}"
                );
            }
            app.open(Page::LikedSongs);
            let name = app.user.as_ref().unwrap().shown_name().into_owned();
            let account = accessible_node(&tree, &name, Role::Button);
            accessible_frame(
                &ctx,
                &mut app,
                vec![accessible_action(account, AccessibleAction::Click, None)],
            );
            let tree = accessible_frame(&ctx, &mut app, vec![]);
            let home = accessible_node(&tree, "Home", Role::Button);
            accessible_frame(
                &ctx,
                &mut app,
                vec![accessible_action(home, AccessibleAction::Click, None)],
            );
            assert_eq!(app.page(), &Page::Home);
            app.backend.shutdown();
        }
    }

    #[test]
    fn library_grid_toggle_is_accessible_and_persistent() {
        use crate::settings::MapLayout;
        use egui::accesskit::Toggled;
        use egui::accesskit::{Action as AccessibleAction, Role};
        let (ctx, mut app) = accessible_app("library-grid-toggle");
        // The four views sit side by side in the header: one click each.
        let choose = |app: &mut App, choice: &str| {
            let tree = accessible_frame(&ctx, app, vec![]);
            let view = accessible_node(&tree, choice, Role::RadioButton);
            accessible_frame(
                &ctx,
                app,
                vec![accessible_action(view, AccessibleAction::Click, None)],
            );
            accessible_frame(&ctx, app, vec![])
        };
        let chosen = |tree: &egui::accesskit::TreeUpdate| {
            tree.nodes
                .iter()
                .filter(|(_, node)| {
                    node.role() == Role::RadioButton
                        && node.toggled() == Some(Toggled::True)
                        && node
                            .label()
                            .is_some_and(|label| label.starts_with("Show as"))
                })
                .filter_map(|(_, node)| node.label().map(str::to_owned))
                .collect::<Vec<_>>()
        };
        let tree = choose(&mut app, "Show as grid");
        assert!(app.settings.sidebar_grid);
        assert_eq!(chosen(&tree), ["Show as grid"]);

        let tree = choose(&mut app, "Show as circles");
        assert!(app.settings.sidebar_map, "the map stands in for the cards");
        assert_eq!(app.map_layout(true), MapLayout::Circles);
        assert_eq!(
            app.settings.home.map_layout,
            MapLayout::Tree,
            "Home keeps its own view"
        );
        assert_eq!(chosen(&tree), ["Show as circles"]);
        assert!(
            tree.nodes
                .iter()
                .all(|(_, node)| node.label() != Some("Circles")),
            "the header chooses the layout, so the sidebar's map has no chips for it"
        );

        let tree = choose(&mut app, "Show as tree");
        assert!(app.settings.sidebar_map);
        assert_eq!(app.map_layout(true), MapLayout::Tree);
        assert_eq!(chosen(&tree), ["Show as tree"]);

        let tree = choose(&mut app, "Show as list");
        assert!(!app.settings.sidebar_grid);
        assert!(!app.settings.sidebar_map);
        assert_eq!(chosen(&tree), ["Show as list"]);
        assert!(tree.nodes.iter().any(|(_, node)| {
            node.role() == Role::Button && node.label() == Some("Discover Weekly")
        }));

        // The narrowest sidebar has no room for the views beside the
        // heading: they take a line of their own under it, full size and
        // still one click each.
        app.settings.sidebar_width = crate::ui::SIDEBAR_MIN_WIDTH;
        let _ = accessible_frame(&ctx, &mut app, vec![]);
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        assert_eq!(chosen(&tree), ["Show as list"], "the views stay in view");
        let bounds = |tree: &egui::accesskit::TreeUpdate, label: &str, role: Role| {
            let id = accessible_node(tree, label, role);
            tree.nodes
                .iter()
                .find(|(node, _)| *node == id)
                .and_then(|(_, node)| node.bounds())
                .expect("placed")
        };
        let hide = bounds(&tree, "Hide pane 2 (Ctrl+B)", Role::Button);
        let grid = bounds(&tree, "Show as grid", Role::RadioButton);
        assert!(grid.y0 >= hide.y1, "under the heading: {hide:?} {grid:?}");
        choose(&mut app, "Show as grid");
        assert!(app.settings.sidebar_grid);
        app.backend.shutdown();
    }

    #[test]
    fn library_folder_accessibility_labels_follow_the_locale() {
        use crate::i18n::Locale;
        use crate::player::RootlistEntry::{FolderEnd, FolderStart};
        use egui::accesskit::Role;
        let (ctx, mut app) = accessible_app("library-folder-labels");
        app.locale = Locale::German;
        app.rootlist = vec![
            FolderStart {
                id: "focus".into(),
                name: "Focus".into(),
            },
            FolderEnd,
            FolderStart {
                id: "weekend".into(),
                name: "Weekend".into(),
            },
            FolderEnd,
        ];
        app.collapsed_folders = vec!["weekend".into()];

        // In the list, a row opens its folder and its arrow rolls it up or
        // out in place; each says so.
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        accessible_node(&tree, "Focus, Ordner, ausgeklappt", Role::Button);
        accessible_node(&tree, "Weekend, Ordner, eingeklappt", Role::Button);
        accessible_node(&tree, "Focus einklappen", Role::Button);
        accessible_node(&tree, "Weekend ausklappen", Role::Button);

        // The grid has no arrows: its folders are cards that open, their
        // contents inside them.
        app.settings.sidebar_grid = true;
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        accessible_node(&tree, "Focus, Ordner, eingeklappt", Role::Button);
        accessible_node(&tree, "Weekend, Ordner, eingeklappt", Role::Button);
        app.backend.shutdown();
    }

    #[test]
    fn library_context_menu_labels_follow_the_locale() {
        use crate::i18n::{Locale, gettext};
        use egui::accesskit::{Action as AccessibleAction, Role};
        let (ctx, mut app) = accessible_app("library-menu-locale");
        app.locale = Locale::German;
        app.settings.liked_songs_pinned = false;
        // The pin item belongs to the order that shows pins.
        app.settings.library_sort.insert(
            crate::settings::LibraryShelf::Playlists,
            crate::settings::LibrarySort::Spotify,
        );
        let row = |tree: &egui::accesskit::TreeUpdate, label: &str| {
            let bounds = tree
                .nodes
                .iter()
                .find(|(_, node)| {
                    node.role() == Role::Button
                        && node.label() == Some(label)
                        && node.bounds().is_some_and(|bounds| bounds.x0 < 250.0)
                })
                .unwrap_or_else(|| panic!("missing sidebar row {label}"))
                .1
                .bounds()
                .unwrap();
            egui::Rect::from_min_max(
                egui::pos2(bounds.x0 as f32, bounds.y0 as f32),
                egui::pos2(bounds.x1 as f32, bounds.y1 as f32),
            )
        };

        let tree = accessible_frame(&ctx, &mut app, vec![]);
        let liked = row(&tree, &gettext(Locale::German, "Liked Songs")).center();
        accessible_frame(
            &ctx,
            &mut app,
            pointer_click(liked, egui::PointerButton::Secondary),
        );
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        accessible_node(&tree, &gettext(Locale::German, "Play"), Role::Button);
        let pin = accessible_node(&tree, &gettext(Locale::German, "Pin to top"), Role::Button);
        accessible_frame(
            &ctx,
            &mut app,
            vec![accessible_action(pin, AccessibleAction::Click, None)],
        );

        let tree = accessible_frame(&ctx, &mut app, vec![]);
        let liked = row(&tree, &gettext(Locale::German, "Liked Songs")).center();
        accessible_frame(
            &ctx,
            &mut app,
            pointer_click(liked, egui::PointerButton::Secondary),
        );
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        accessible_node(&tree, &gettext(Locale::German, "Unpin"), Role::Button);
        app.backend.shutdown();
    }

    /// A playlist in the Library offers Move to folder and Pin from its own
    /// page's More menu too, as its row in the Library does; one not in the
    /// Library does not.
    #[cfg(feature = "demo")]
    #[test]
    fn a_library_playlists_page_menu_offers_move_to_folder_and_pin() {
        use egui::accesskit::{Action as AccessibleAction, Role};
        let (ctx, mut app) = accessible_app("page-menu-library-items");
        apply_flags(&mut app, None, Some("folders"));
        // Folders change over a playback session, signed in.
        app.local_ready = true;
        app.auth = AuthStatus::Connected {
            username: "demo".into(),
        };
        let rows = app.rootlist.clone();
        app.adopt_rootlist_offline(rows);
        assert!(app.folders_editable());
        let offered = |app: &mut App, page: Page| {
            app.open(page);
            accessible_frame(&ctx, app, vec![]);
            let tree = accessible_frame(&ctx, app, vec![]);
            // The page's own More, above its songs' More buttons.
            let more = tree
                .nodes
                .iter()
                .filter(|(_, node)| node.role() == Role::Button && node.label() == Some("More"))
                .min_by(|a, b| {
                    let y = |node: &egui::accesskit::Node| node.bounds().map_or(f64::MAX, |b| b.y0);
                    y(&a.1).total_cmp(&y(&b.1))
                })
                .map(|(id, _)| *id)
                .expect("the page's More");
            accessible_frame(
                &ctx,
                app,
                vec![accessible_action(more, AccessibleAction::Click, None)],
            );
            let tree = accessible_frame(&ctx, app, vec![]);
            let has = |label: &str| {
                tree.nodes
                    .iter()
                    .any(|(_, node)| node.label() == Some(label))
            };
            (has("Move to folder"), has("Pin to top") || has("Unpin"))
        };
        assert!(
            crate::ui::sidebar::in_library(&app, "spotify:playlist:pl1"),
            "the demo's playlist is in the Library"
        );
        let (moves, pins) = offered(&mut app, Page::Playlist("pl1".into()));
        assert!(moves, "Move to folder on the playlist's page");
        assert!(pins, "Pin on the playlist's page");
        // Pin in menus, off, leaves it out.
        app.settings.menu_items.pin = false;
        accessible_frame(
            &ctx,
            &mut app,
            vec![egui::Event::Key {
                key: egui::Key::Escape,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            }],
        );
        let (moves, pins) = offered(&mut app, Page::Playlist("pl1".into()));
        assert!(moves && !pins, "Pin left out, Move to folder kept");
        app.backend.shutdown();
    }

    /// The picker window chooses as a list or on the map: Move to folder
    /// moves a playlist into the folder clicked, in the list or on the map
    /// in any layout; on the map what cannot take it does nothing.
    #[cfg(feature = "demo")]
    #[test]
    fn the_picker_window_moves_a_playlist_from_the_list_or_the_map() {
        use crate::folders::Row;
        use crate::model::{PickTarget, PickView};
        use crate::settings::MapLayout;
        use egui::accesskit::{Action as AccessibleAction, Role};
        let ready = || {
            let (ctx, mut app) = accessible_app("picker-window");
            apply_flags(&mut app, None, Some("folders"));
            app.local_ready = true;
            app.auth = AuthStatus::Connected {
                username: "demo".into(),
            };
            let rows = app.rootlist.clone();
            app.adopt_rootlist_offline(rows);
            assert!(app.folders_editable());
            (ctx, app)
        };
        let release = "spotify:playlist:pl4".to_string();
        let row = Row::Playlist(release.clone());
        // In the window, which stands clear of the sidebar's rows.
        let named = |tree: &egui::accesskit::TreeUpdate, start: &str| {
            tree.nodes
                .iter()
                .filter(|(_, node)| node.role() == Role::Button)
                .filter(|(_, node)| node.bounds().is_some_and(|bounds| bounds.x0 > 276.0))
                .filter(|(_, node)| {
                    node.label().is_some_and(|label| {
                        label.trim_start() == start || label.starts_with(&format!("{start}, "))
                    })
                })
                .map(|(id, _)| *id)
                .next_back()
        };
        for view in [
            PickView::List,
            PickView::Map(MapLayout::Tree),
            PickView::Map(MapLayout::Circles),
        ] {
            let (ctx, mut app) = ready();
            assert_eq!(
                crate::folders::parent(&app.rootlist, &row),
                None,
                "{view:?}: at the top"
            );
            app.apply(
                Action::OpenPicker(PickTarget::Folder(row.clone()), view),
                &ctx,
            );
            for _ in 0..60 {
                accessible_frame(&ctx, &mut app, vec![]);
            }
            let tree = accessible_frame(&ctx, &mut app, vec![]);
            if let PickView::Map(_) = view {
                // Another playlist cannot take it: nothing happens.
                let other = named(&tree, "Sunday morning").expect("a playlist on the map");
                accessible_frame(
                    &ctx,
                    &mut app,
                    vec![accessible_action(other, AccessibleAction::Click, None)],
                );
                accessible_frame(&ctx, &mut app, vec![]);
                assert!(app.picker.is_some(), "{view:?}: still open");
            }
            let tree = accessible_frame(&ctx, &mut app, vec![]);
            let focus = named(&tree, "Focus").unwrap_or_else(|| panic!("{view:?}: the folder"));
            accessible_frame(
                &ctx,
                &mut app,
                vec![accessible_action(focus, AccessibleAction::Click, None)],
            );
            accessible_frame(&ctx, &mut app, vec![]);
            assert!(app.picker.is_none(), "{view:?}: a choice closes it");
            assert_eq!(
                crate::folders::parent(&app.rootlist, &row).as_deref(),
                Some("f1"),
                "{view:?}: moved into Focus"
            );
            app.backend.shutdown();
        }
    }

    /// Add to playlist on the map: a playlist that cannot take songs does
    /// nothing, one that can takes them and closes the window.
    #[test]
    fn the_picker_window_adds_to_a_playlist_picked_on_the_map() {
        use crate::model::{PickTarget, PickView};
        use crate::settings::MapLayout;
        use egui::accesskit::{Action as AccessibleAction, Role};
        let (ctx, mut app) = accessible_app("picker-add");
        // A page with no playlist cards, so their names are the window's.
        app.open(Page::Settings);
        let editable = app.editable_playlists();
        let (_, target) = editable
            .iter()
            .find(|(id, _)| id != "pl1")
            .cloned()
            .expect("a playlist of one's own");
        let named = |tree: &egui::accesskit::TreeUpdate, start: &str| {
            tree.nodes
                .iter()
                .filter(|(_, node)| node.role() == Role::Button)
                .filter(|(_, node)| node.bounds().is_some_and(|bounds| bounds.x0 > 276.0))
                .filter(|(_, node)| {
                    node.label().is_some_and(|label| {
                        label == start || label.starts_with(&format!("{start}, "))
                    })
                })
                .map(|(id, _)| *id)
                .next_back()
        };
        for layout in [MapLayout::Circles, MapLayout::Graph] {
            app.apply(
                Action::OpenPicker(PickTarget::AddPlaylist("pl1".into()), PickView::Map(layout)),
                &ctx,
            );
            for _ in 0..60 {
                accessible_frame(&ctx, &mut app, vec![]);
            }
            let tree = accessible_frame(&ctx, &mut app, vec![]);
            if let Some(spotify) = named(&tree, "Discover Weekly") {
                accessible_frame(
                    &ctx,
                    &mut app,
                    vec![accessible_action(spotify, AccessibleAction::Click, None)],
                );
                accessible_frame(&ctx, &mut app, vec![]);
                assert!(
                    app.picker.is_some(),
                    "{layout:?}: Spotify's own takes nothing"
                );
            }
            let tree = accessible_frame(&ctx, &mut app, vec![]);
            let own = named(&tree, &target).unwrap_or_else(|| panic!("{layout:?}: {target}"));
            accessible_frame(
                &ctx,
                &mut app,
                vec![accessible_action(own, AccessibleAction::Click, None)],
            );
            accessible_frame(&ctx, &mut app, vec![]);
            assert!(app.picker.is_none(), "{layout:?}: added, and closed");
        }
        app.backend.shutdown();
    }

    /// Pin, Radio and Open in Spotify show in menus by default, and each
    /// setting leaves its item out.
    #[cfg(feature = "demo")]
    #[test]
    fn menu_settings_leave_out_pin_radio_and_open_in_spotify() {
        use egui::accesskit::{Action as AccessibleAction, Role};
        let (ctx, mut app) = accessible_app("menu-items-settings");
        apply_flags(&mut app, None, Some("folders"));
        let older: crate::settings::Settings = serde_json::from_str("{}").unwrap();
        assert_eq!(older.menu_items, crate::settings::MenuItems::default());
        let offered = |app: &mut App| {
            app.open(Page::Playlist("pl1".into()));
            accessible_frame(&ctx, app, vec![]);
            let tree = accessible_frame(&ctx, app, vec![]);
            let more = tree
                .nodes
                .iter()
                .filter(|(_, node)| node.role() == Role::Button && node.label() == Some("More"))
                .min_by(|a, b| {
                    let y = |node: &egui::accesskit::Node| node.bounds().map_or(f64::MAX, |b| b.y0);
                    y(&a.1).total_cmp(&y(&b.1))
                })
                .map(|(id, _)| *id)
                .expect("the page's More");
            accessible_frame(
                &ctx,
                app,
                vec![accessible_action(more, AccessibleAction::Click, None)],
            );
            let tree = accessible_frame(&ctx, app, vec![]);
            let has = |label: &str| {
                tree.nodes
                    .iter()
                    .any(|(_, node)| node.label() == Some(label))
            };
            let shown = (
                has("Pin to top") || has("Unpin"),
                has("Go to playlist radio"),
                has("Open in Spotify"),
            );
            // Close the menu for the next look.
            accessible_frame(
                &ctx,
                app,
                vec![egui::Event::Key {
                    key: egui::Key::Escape,
                    physical_key: None,
                    pressed: true,
                    repeat: false,
                    modifiers: egui::Modifiers::NONE,
                }],
            );
            accessible_frame(&ctx, app, vec![]);
            shown
        };
        let (_, radio, open) = offered(&mut app);
        assert!(radio && open, "shown by default");
        app.settings.menu_items.radio = false;
        app.settings.menu_items.open_in_spotify = false;
        let (_, radio, open) = offered(&mut app);
        assert!(!radio && !open, "left out");
        app.settings.menu_items.pin = false;
        let (pin, _, _) = offered(&mut app);
        assert!(!pin, "Pin left out");
        app.backend.shutdown();
    }

    #[test]
    fn the_liked_songs_menu_is_as_narrow_as_the_other_menus() {
        use egui::accesskit::Role;
        let (ctx, mut app) = accessible_app("liked-menu-width");
        let button = |tree: &egui::accesskit::TreeUpdate, label: &str| {
            let bounds = tree
                .nodes
                .iter()
                .find(|(_, node)| node.role() == Role::Button && node.label() == Some(label))
                .unwrap_or_else(|| panic!("missing button {label}"))
                .1
                .bounds()
                .unwrap();
            (
                bounds.x0 as f32,
                bounds.x1 as f32,
                bounds.y0 as f32,
                bounds.y1 as f32,
            )
        };

        let tree = accessible_frame(&ctx, &mut app, vec![]);
        let (x0, x1, y0, y1) = button(&tree, "Liked Songs");
        accessible_frame(
            &ctx,
            &mut app,
            pointer_click(
                egui::pos2((x0 + x1) / 2.0, (y0 + y1) / 2.0),
                egui::PointerButton::Secondary,
            ),
        );
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        // A menu item spans its menu, so its width is the menu's.
        let (x0, x1, _, _) = button(&tree, "Play");
        assert!(x1 - x0 <= 300.0, "the menu is {} points wide", x1 - x0);
        app.backend.shutdown();
    }

    #[test]
    fn library_grid_ignores_song_and_card_drops_behind_expanded_art() {
        use egui::accesskit::Role;
        let (ctx, mut app) = accessible_app("library-grid-art-drops");
        app.settings.sidebar_grid = true;
        app.settings.art_expanded = true;
        assert!(app.now_playing().unwrap().art_url.is_some());
        let frame = |ctx: &egui::Context, app: &mut App, events| {
            let mut output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(1280.0, 800.0),
                    )),
                    events,
                    ..Default::default()
                },
                |ui| crate::ui::sidebar::show(app, ui),
            );
            output.textures_delta.clear();
            output
                .platform_output
                .accesskit_update
                .expect("sidebar tree")
        };
        let tree = frame(&ctx, &mut app, vec![]);
        let art = ctx
            .read_response(egui::Id::new("sidebar-art"))
            .expect("expanded artwork")
            .rect;
        let playlists = app.library.playlists.get().expect("demo playlists");
        // Pick an editable card actually covered by the artwork, regardless
        // of platform font metrics and title-bar height.
        let pos = tree
            .nodes
            .iter()
            .find_map(|(_, node)| {
                let label = node.label()?;
                if node.role() != Role::Button
                    || !playlists
                        .iter()
                        .any(|playlist| playlist.name == label && app.can_edit_playlist(playlist))
                {
                    return None;
                }
                let bounds = node.bounds()?;
                let card = egui::Rect::from_min_max(
                    egui::pos2(bounds.x0 as f32, bounds.y0 as f32),
                    egui::pos2(bounds.x1 as f32, bounds.y1 as f32),
                );
                let overlap = card.intersect(art);
                (overlap.width() > 16.0 && overlap.height() > 16.0).then(|| overlap.center())
            })
            .expect("an editable card behind the artwork");
        // A visible card, for the control drop that must still land.
        let visible = tree
            .nodes
            .iter()
            .find_map(|(_, node)| {
                let bounds = (node.role() == Role::Button && node.label() == Some("Liked Songs"))
                    .then(|| node.bounds())
                    .flatten()?;
                Some(egui::pos2(bounds.x0 as f32 + 24.0, bounds.y0 as f32 + 24.0))
            })
            .expect("Liked Songs card");
        assert!(!art.contains(visible));
        let release = |app: &mut App, pos| {
            frame(&ctx, app, vec![egui::Event::PointerMoved(pos)]);
            frame(
                &ctx,
                app,
                vec![egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: egui::Modifiers::NONE,
                }],
            );
        };
        app.actions.clear();
        let song = PlayableItem::Track(Track {
            uri: "spotify:track:art-drop".into(),
            name: "Art drop".into(),
            ..Default::default()
        });
        egui::DragAndDrop::set_payload(
            &ctx,
            DragTrack {
                title: "Art drop".into(),
                image: None,
                items: vec![song],
                from: None,
                source_playlist: None,
            },
        );
        release(&mut app, pos);
        assert!(!app.actions.iter().any(|action| matches!(
            action,
            Action::AddToPlaylist { .. } | Action::SetSavedMany { .. }
        )));
        egui::DragAndDrop::clear_payload(&ctx);

        let drag_card = || {
            egui::DragAndDrop::set_payload(
                &ctx,
                DragEntry {
                    uri: "spotify:playlist:pl1".into(),
                    title: "Late night focus".into(),
                    image: None,
                },
            );
        };
        let rearranged = |app: &App| {
            app.actions.iter().any(|action| {
                matches!(
                    action,
                    Action::ArrangeLibrary { .. }
                        | Action::EditFolders(_)
                        | Action::EditLibraryTree(_)
                )
            })
        };
        drag_card();
        release(&mut app, pos);
        assert!(!rearranged(&app), "a card dropped on the artwork moved");
        egui::DragAndDrop::clear_payload(&ctx);

        drag_card();
        release(&mut app, visible);
        assert!(rearranged(&app), "a card dropped on a visible card stayed");
        egui::DragAndDrop::clear_payload(&ctx);
        app.backend.shutdown();
    }

    #[test]
    fn library_grid_highlights_a_song_drop_target_during_drag() {
        use egui::accesskit::Role;
        let (ctx, mut app) = accessible_app("library-grid-drop-highlight");
        app.settings.sidebar_grid = true;
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        let liked = tree
            .nodes
            .iter()
            .find_map(|(_, node)| {
                (node.role() == Role::Button && node.label() == Some("Liked Songs"))
                    .then(|| node.bounds())
                    .flatten()
            })
            .expect("Liked Songs card");
        let pos = egui::pos2(liked.x0 as f32 + 24.0, liked.y0 as f32 + 24.0);
        egui::DragAndDrop::set_payload(
            &ctx,
            DragTrack {
                title: "Art drop".into(),
                image: None,
                items: vec![PlayableItem::Track(Track {
                    uri: "spotify:track:highlight".into(),
                    ..Default::default()
                })],
                from: None,
                source_playlist: None,
            },
        );
        let run = |app: &mut App, events| {
            let mut output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(1280.0, 800.0),
                    )),
                    events,
                    ..Default::default()
                },
                |ui| app.frame_ui(ui),
            );
            output.textures_delta.clear();
            output
        };
        // Hold the button down away from the card, as a real drag does:
        // egui then stops reporting other widgets as hovered, so the
        // outline has to follow the pointer instead.
        let start = egui::pos2(900.0, 400.0);
        run(
            &mut app,
            vec![
                egui::Event::PointerMoved(start),
                egui::Event::PointerButton {
                    pos: start,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
        run(&mut app, vec![egui::Event::PointerMoved(pos)]);
        let output = run(&mut app, vec![egui::Event::PointerMoved(pos)]);
        assert!(ctx.input(|input| input.pointer.primary_down()));
        assert!(
            output.shapes.iter().any(|clipped| matches!(&clipped.shape,
                egui::epaint::Shape::Rect(rect)
                    if rect.stroke.width == 2.0
                        && rect.stroke.color == app.palette.accent
                        && rect.rect.contains(pos)
            )),
            "no accent outline on the drop target"
        );
        egui::DragAndDrop::clear_payload(&ctx);
        app.backend.shutdown();
    }

    #[test]
    fn library_grid_cards_navigate_and_their_corner_buttons_play() {
        use egui::accesskit::{Action as AccessibleAction, Role};
        let (ctx, mut app) = accessible_app("library-grid-card-actions");
        app.settings.sidebar_grid = true;
        app.open(Page::Search);

        let tree = accessible_frame(&ctx, &mut app, vec![]);
        let card = accessible_node(&tree, "Sunday morning", Role::Button);
        let previous_context = app.playing_context_uri();
        accessible_frame(
            &ctx,
            &mut app,
            vec![accessible_action(card, AccessibleAction::Click, None)],
        );
        // A click in the Library's pane opens there; the middle keeps its page.
        assert_eq!(app.library_pane_page(), Some(&Page::Playlist("pl2".into())));
        assert_eq!(app.page(), &Page::Search);
        assert_eq!(app.playing_context_uri(), previous_context);
        app.apply(Action::LeaveLibraryPage, &ctx);

        let tree = accessible_frame(&ctx, &mut app, vec![]);
        let play = accessible_node(&tree, "Play Sunday morning", Role::Button);
        accessible_frame(
            &ctx,
            &mut app,
            vec![accessible_action(play, AccessibleAction::Click, None)],
        );
        assert_eq!(
            app.playing_context_uri().as_deref(),
            Some("spotify:playlist:pl2")
        );
        assert_eq!(app.library_pane_page(), None, "playing opens nothing");
        app.backend.shutdown();
    }

    #[test]
    fn double_clicking_a_library_grid_card_only_navigates() {
        let (ctx, mut app) = accessible_app("library-grid-double-click");
        app.settings.sidebar_grid = true;
        app.open(Page::Search);
        let view = crate::ui::sidebar::show;
        view_frame(&ctx, &mut app, vec![], view);
        let painted = view_frame(&ctx, &mut app, vec![], view);
        let card = sidebar_text(&painted, "Sunday morning").center();
        app.actions.clear();

        let [first, second] = double_click(card);
        view_frame(&ctx, &mut app, first, view);
        view_frame(&ctx, &mut app, second, view);

        assert!(played_contexts(&app).is_empty());
        assert!(
            app.actions
                .iter()
                .any(|action| matches!(action, Action::OpenFrom { page: Page::Playlist(id), .. } if id == "pl2"))
        );
        app.backend.shutdown();
    }

    #[test]
    fn library_sorts_finish_paging_without_retrying_failed_pages() {
        use crate::settings::{LibraryShelf, LibrarySort};
        for (shelf, label, page) in [
            (LibraryShelf::Albums, "Albums", Page::Albums),
            (LibraryShelf::Artists, "Artists", Page::Artists),
            (LibraryShelf::Podcasts, "Podcasts", Page::Podcasts),
        ] {
            let (ctx, mut app) = accessible_app(&format!("library-sort-paging-{shelf:?}"));
            let view = crate::ui::sidebar::show;
            app.settings.library_sort.insert(shelf, LibrarySort::Name);
            // Wide enough for the kinds to be named in words.
            app.settings.sidebar_width = 420.0;
            app.library.albums.next_offset = Some(50);
            app.library.artists.complete = false;
            app.library.artists.after = Some("next".into());
            app.library.shows.next_offset = Some(50);
            view_frame(&ctx, &mut app, vec![], view);
            let painted = view_frame(&ctx, &mut app, vec![], view);
            let position = painted
                .iter()
                .find(|(text, _)| text == label)
                .unwrap_or_else(|| panic!("{label} not drawn: {painted:?}"))
                .1
                .center();
            view_frame(
                &ctx,
                &mut app,
                pointer_click(position, egui::PointerButton::Primary),
                view,
            );
            // Only the ticked kinds are kept, as the app keeps them after
            // the frame; what that frame asked to load is asked again.
            for action in std::mem::take(&mut app.actions) {
                if matches!(action, Action::SetLibraryKinds(_)) {
                    app.apply(action, &ctx);
                }
            }
            view_frame(&ctx, &mut app, vec![], view);
            assert!(
                app.actions
                    .iter()
                    .any(|action| matches!(action, Action::LoadMore(found) if *found == page))
            );
            app.actions.clear();
            app.library.albums.error = Some("Try again later".into());
            app.library.artists.error = Some("Try again later".into());
            app.library.shows.error = Some("Try again later".into());
            for _ in 0..3 {
                view_frame(&ctx, &mut app, vec![], view);
                assert!(
                    !app.actions
                        .iter()
                        .any(|action| matches!(action, Action::LoadMore(found) if *found == page)),
                    "failed pages must not retry every frame"
                );
            }
            app.backend.shutdown();
        }
    }

    #[test]
    fn slow_banner_closes_or_opens_personal_app_setup() {
        use egui::accesskit::{Action as AccessibleAction, Role};

        for setup in [false, true] {
            let (ctx, mut app) = accessible_app(&format!("slow-banner-{setup}"));
            app.slow_banner = true;
            accessible_frame(&ctx, &mut app, vec![]);
            let tree = accessible_frame(&ctx, &mut app, vec![]);
            let button = accessible_node(
                &tree,
                if setup {
                    "Register Sirensong"
                } else {
                    "Close banner"
                },
                Role::Button,
            );
            accessible_frame(
                &ctx,
                &mut app,
                vec![accessible_action(button, AccessibleAction::Click, None)],
            );
            assert!(!app.slow_banner);
            assert!(app.dialog.is_none());
            if setup {
                assert_eq!(app.page(), &Page::Settings);
                assert_eq!(app.settings.slow_app_banner.dismissals, 0);
            } else {
                assert_eq!(app.settings.slow_app_banner.dismissals, 1);
            }
            app.backend.shutdown();
        }
    }

    #[test]
    fn audio_key_banner_opens_the_device_picker_or_closes() {
        use egui::accesskit::{Action as AccessibleAction, Role};

        for other_device in [false, true] {
            let (ctx, mut app) = accessible_app(&format!("audio-key-banner-{other_device}"));
            app.audio_key_banner = true;
            app.slow_banner = true;
            app.show_devices = false;
            let title = "Spotify won't let this computer play this song right now.";
            let shows = |tree: &egui::accesskit::TreeUpdate, text: &str| {
                tree.nodes
                    .iter()
                    .any(|(_, node)| node.label() == Some(text) || node.value() == Some(text))
            };
            app.dialog = Some(Dialog::Shortcuts);
            accessible_frame(&ctx, &mut app, vec![]);
            let tree = accessible_frame(&ctx, &mut app, vec![]);
            assert!(!shows(&tree, title), "not over a dialog");
            app.dialog = None;
            accessible_frame(&ctx, &mut app, vec![]);
            let tree = accessible_frame(&ctx, &mut app, vec![]);
            assert!(shows(&tree, title));
            assert!(
                !shows(&tree, "Spotify is being slow on the shared sign-in."),
                "one banner at a time, the audio key's first"
            );
            let button = accessible_node(
                &tree,
                if other_device {
                    "Play on another device"
                } else {
                    "Close banner"
                },
                Role::Button,
            );
            accessible_frame(
                &ctx,
                &mut app,
                vec![accessible_action(button, AccessibleAction::Click, None)],
            );
            if other_device {
                assert!(app.show_devices, "the device picker opens");
                assert!(app.audio_key_banner, "until a device is chosen");
            } else {
                assert!(!app.audio_key_banner);
                assert!(app.slow_banner, "the slow banner's turn comes next");
            }
            app.backend.shutdown();
        }
    }

    #[test]
    fn personal_app_intro_can_be_dismissed_or_open_setup_with_keyboard_focus() {
        use egui::accesskit::{Action as AccessibleAction, Role};

        for setup in [false, true] {
            let (ctx, mut app) = accessible_app(&format!("personal-app-intro-{setup}"));
            app.dialog = Some(Dialog::PersonalAppIntro);
            accessible_frame(&ctx, &mut app, vec![]);
            let tree = accessible_frame(&ctx, &mut app, vec![]);
            let button = accessible_node(
                &tree,
                if setup {
                    "Register Sirensong"
                } else {
                    "Not now"
                },
                Role::Button,
            );
            accessible_frame(
                &ctx,
                &mut app,
                vec![accessible_action(button, AccessibleAction::Click, None)],
            );
            assert!(app.dialog.is_none());
            assert!(app.settings.personal_app_intro_seen);
            if setup {
                assert_eq!(app.page(), &Page::Settings);
                accessible_frame(&ctx, &mut app, vec![]);
                assert!(
                    ctx.memory(|memory| memory.has_focus(egui::Id::new("personal-web-client-id")))
                );
            }
            app.backend.shutdown();
        }
        let (ctx, mut app) = accessible_app("personal-app-intro-escape");
        app.dialog = Some(Dialog::PersonalAppIntro);
        accessible_frame(&ctx, &mut app, vec![]);
        accessible_frame(
            &ctx,
            &mut app,
            vec![keyboard(egui::Key::Escape, egui::Modifiers::NONE)],
        );
        assert!(app.dialog.is_none());
        assert!(app.settings.personal_app_intro_seen);
        app.backend.shutdown();
    }

    fn settings_filter(ctx: &egui::Context) -> String {
        ctx.data_mut(|data| {
            data.get_temp::<String>(egui::Id::new("settings-filter"))
                .unwrap_or_default()
        })
    }

    #[test]
    fn update_window_keeps_downloads_running_and_waits_for_restart() {
        use crate::updates::{DownloadState, Installation, Kind, Prepared};
        use egui::accesskit::{Action as AccessibleAction, Role};
        let (ctx, mut app) = accessible_app("update-window");
        app.update = Some(crate::updates::Release {
            version: "9.9.9".into(),
            url: "https://example.invalid/release".into(),
            published_at: None,
        });
        let installation = Installation {
            executable: std::path::PathBuf::from("/test/spotifast"),
            kind: Kind::Portable,
        };
        app.update_support = Some(Ok(installation.clone()));
        assert!(!app.show_update);
        app.actions.push(Action::ShowUpdate);
        accessible_frame(&ctx, &mut app, vec![]);
        // The window's first frame only measures it, and egui keeps
        // widgets it has not shown out of the screen-reader tree.
        accessible_frame(&ctx, &mut app, vec![]);
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        let download = accessible_node(&tree, "Download update", Role::Button);
        accessible_frame(
            &ctx,
            &mut app,
            vec![accessible_action(download, AccessibleAction::Click, None)],
        );
        assert!(matches!(
            app.update_download,
            DownloadState::Downloading { .. }
        ));
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        let close = accessible_node(&tree, "Close update", Role::Button);
        accessible_frame(
            &ctx,
            &mut app,
            vec![accessible_action(close, AccessibleAction::Click, None)],
        );
        assert!(!app.show_update);
        assert!(matches!(
            app.update_download,
            DownloadState::Downloading { .. }
        ));
        app.update_download =
            DownloadState::Ready(Box::new(Prepared::sample(installation, "9.9.9")));
        accessible_frame(&ctx, &mut app, vec![]);
        assert!(!app.show_update);
        assert!(matches!(app.update_download, DownloadState::Ready(_)));
        app.actions.push(Action::ShowUpdate);
        accessible_frame(&ctx, &mut app, vec![]);
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        let restart = accessible_node(&tree, "Restart to update", Role::Button);
        accessible_frame(
            &ctx,
            &mut app,
            vec![accessible_action(restart, AccessibleAction::Click, None)],
        );
        assert!(matches!(app.update_download, DownloadState::Installing));
        app.backend.shutdown();
    }

    /// Cmd+F selects what is already in the search field, so typing
    /// replaces the query rather than adding to it.
    #[test]
    fn cmd_f_selects_the_search_query() {
        let (ctx, mut app) = accessible_app("search-select-on-focus");
        app.open(Page::Home);
        let id = egui::Id::new("global-search");
        let press_cmd_f = || {
            vec![egui::Event::Key {
                key: egui::Key::F,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::COMMAND,
            }]
        };

        // The shortcut becomes an action in this frame; the top bar focuses
        // the field and sets the selection on the next.
        accessible_frame(&ctx, &mut app, press_cmd_f());
        accessible_frame(&ctx, &mut app, vec![]);
        accessible_frame(&ctx, &mut app, vec![]);

        let range = egui::TextEdit::load_state(&ctx, id)
            .and_then(|state| state.cursor.char_range())
            .expect("the search field's cursor");
        assert_eq!(
            (range.secondary.index.0, range.primary.index.0),
            (0, 6),
            "the whole query is selected"
        );
        assert!(
            ctx.memory(|memory| memory.has_focus(id)),
            "the field keeps focus"
        );

        // A character in the frame after Cmd+F must replace the query. The
        // old order processed it before the selection, so it appended to
        // the old query and only then selected the updated one. Cover a
        // multibyte query too: the selection counts characters, not bytes.
        for query in ["Bonobo", "Björk"] {
            app.search.query = query.into();
            let end = query.chars().count();
            let mut state = egui::TextEdit::load_state(&ctx, id).expect("the field's state");
            state
                .cursor
                .set_char_range(Some(egui::text::CCursorRange::one(
                    egui::text::CCursor::new(end),
                )));
            state.store(&ctx, id);
            accessible_frame(&ctx, &mut app, press_cmd_f());
            accessible_frame(&ctx, &mut app, vec![egui::Event::Text("a".into())]);
            assert_eq!(
                app.search.query, "a",
                "the first typed character replaces {query}"
            );
        }

        app.backend.shutdown();
    }

    #[test]
    fn the_cross_on_a_recent_search_forgets_only_that_query() {
        use egui::accesskit::{Action as AccessibleAction, Role};
        let (ctx, mut app) = accessible_app("search-history");
        app.open(Page::Search);
        // Recent searches stand in for results only while nothing is searched
        app.search.query.clear();
        app.search.committed.clear();
        accessible_frame(&ctx, &mut app, vec![]);
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        let forget = accessible_node(&tree, "Remove ambient", Role::Button);
        accessible_frame(
            &ctx,
            &mut app,
            vec![accessible_action(forget, AccessibleAction::Click, None)],
        );
        assert_eq!(app.settings.search_history, ["Khruangbin", "Rework"]);
        assert!(
            app.search.committed.is_empty(),
            "the cross must forget a query without running it"
        );
        app.backend.shutdown();
    }

    /// #596: clearing the global search from another page empties the field
    /// without leaving that page.
    #[test]
    fn clearing_the_global_search_stays_on_the_current_page() {
        use egui::accesskit::{Action as AccessibleAction, Role};
        let (ctx, mut app) = accessible_app("global-search-clear");
        app.open(Page::Home);
        accessible_frame(&ctx, &mut app, vec![]);
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        assert!(!app.search.query.is_empty());
        let clear = tree
            .nodes
            .iter()
            .find(|(_, node)| {
                node.label() == Some("Clear")
                    && node.role() == Role::Button
                    && node.bounds().is_some_and(|bounds| bounds.y1 < 80.0)
            })
            .expect("Clear beside the global search")
            .0;
        accessible_frame(
            &ctx,
            &mut app,
            vec![accessible_action(clear, AccessibleAction::Click, None)],
        );
        for _ in 0..3 {
            accessible_frame(&ctx, &mut app, vec![]);
        }
        assert!(app.search.query.is_empty());
        assert!(
            matches!(app.page(), Page::Home),
            "clearing must not open the search page"
        );
        assert!(
            ctx.memory(|memory| memory.has_focus(egui::Id::new("global-search"))),
            "the field stays ready for the next query"
        );
        // Typing a new query still goes to the search page.
        accessible_frame(&ctx, &mut app, vec![egui::Event::Text("Rework".into())]);
        accessible_frame(&ctx, &mut app, vec![]);
        assert_eq!(app.search.query, "Rework");
        assert!(matches!(app.page(), Page::Search));
        app.backend.shutdown();
    }

    #[test]
    fn settings_search_filters_rows_clearing_and_empty_state() {
        use egui::accesskit::{Action as AccessibleAction, Role};
        let (ctx, mut app) = accessible_app("settings-search");
        // The page's own box, with the top bar searching Spotify.
        app.settings.settings_search_in_topbar = false;
        // Compact track list's category, so clearing the search shows it.
        app.settings_category = crate::model::SettingsCategory::Look;
        app.open(Page::Settings);
        accessible_frame(&ctx, &mut app, vec![]);
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        let field = accessible_node(&tree, "Search settings", Role::TextInput);
        // Typing narrows the page to matching rows.
        accessible_frame(
            &ctx,
            &mut app,
            vec![accessible_action(field, AccessibleAction::Focus, None)],
        );
        let tree = accessible_frame(&ctx, &mut app, vec![egui::Event::Text("volume".into())]);
        assert_eq!(settings_filter(&ctx), "volume");
        accessible_node(&tree, "Normalize volume", Role::CheckBox);
        assert!(
            !tree
                .nodes
                .iter()
                .any(|(_, node)| node.label() == Some("Compact track list")),
            "non-matching rows stay hidden while filtering"
        );
        // Clearing the field brings every row back.
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        // The populated demo also has a global search, with its own Clear
        // button. Accessibility tree order does not identify which field a
        // button belongs to. Click the one beside the Settings input.
        let field = accessible_node(&tree, "Search settings", Role::TextInput);
        let field_bounds = tree
            .nodes
            .iter()
            .find(|(id, _)| *id == field)
            .unwrap()
            .1
            .bounds()
            .unwrap();
        let field_y = (field_bounds.y0 + field_bounds.y1) / 2.0;
        let clear_buttons: Vec<_> = tree
            .nodes
            .iter()
            .filter(|(_, node)| node.label() == Some("Clear") && node.role() == Role::Button)
            .collect();
        assert_eq!(clear_buttons.len(), 2, "both searches have a Clear button");
        let clear = clear_buttons
            .iter()
            .find(|(_, node)| {
                node.bounds()
                    .is_some_and(|bounds| bounds.y0 <= field_y && field_y <= bounds.y1)
            })
            .expect("Clear beside Search settings")
            .0;
        let global_search = app.search.query.clone();
        let tree = accessible_frame(
            &ctx,
            &mut app,
            vec![accessible_action(clear, AccessibleAction::Click, None)],
        );
        assert!(settings_filter(&ctx).is_empty());
        assert_eq!(
            app.search.query, global_search,
            "global search stays intact"
        );
        accessible_node(&tree, "Compact track list", Role::CheckBox);
        // Gibberish matches nothing: every section's controls disappear
        // and the empty state takes the page. (Plain labels expose no
        // accesskit name, so the empty state itself is covered through
        // the absence of each section's controls.)
        let field = accessible_node(&tree, "Search settings", Role::TextInput);
        accessible_frame(
            &ctx,
            &mut app,
            vec![accessible_action(field, AccessibleAction::Focus, None)],
        );
        let tree = accessible_frame(&ctx, &mut app, vec![egui::Event::Text("zzznope".into())]);
        assert_eq!(settings_filter(&ctx), "zzznope");
        for (label, role) in [
            ("Sign out", Role::Button),
            ("Normalize volume", Role::CheckBox),
            ("Dark", Role::Button),
            ("Switch to it", Role::Button),
            ("MilkDrop window", Role::CheckBox),
            ("Equalizer", Role::CheckBox),
            ("Clear artwork", Role::Button),
            ("Check for updates", Role::Button),
        ] {
            assert!(
                tree.nodes
                    .iter()
                    .all(|(_, node)| !(node.label() == Some(label) && node.role() == role)),
                "{label} is hidden when nothing matches"
            );
        }
        app.backend.shutdown();
    }

    #[test]
    fn personal_app_setup_clears_a_saved_settings_search() {
        use egui::accesskit::{Action as AccessibleAction, Role};
        let (ctx, mut app) = accessible_app("settings-search-setup");
        app.open(Page::Settings);
        accessible_frame(&ctx, &mut app, vec![]);
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        let field = accessible_node(&tree, "Search settings", Role::TextInput);
        // Search for something that hides the Account section...
        accessible_frame(
            &ctx,
            &mut app,
            vec![accessible_action(field, AccessibleAction::Focus, None)],
        );
        accessible_frame(&ctx, &mut app, vec![egui::Event::Text("theme".into())]);
        assert_eq!(settings_filter(&ctx), "theme");
        // ...leave Settings...
        app.open(Page::Home);
        accessible_frame(&ctx, &mut app, vec![]);
        // ...and enter Personal App setup, which must reveal and focus
        // the Client ID field instead of landing on a filtered-out row.
        app.dialog = Some(Dialog::PersonalAppIntro);
        accessible_frame(&ctx, &mut app, vec![]);
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        let setup = accessible_node(&tree, "Register Sirensong", Role::Button);
        accessible_frame(
            &ctx,
            &mut app,
            vec![accessible_action(setup, AccessibleAction::Click, None)],
        );
        assert_eq!(app.page(), &Page::Settings);
        assert!(
            settings_filter(&ctx).is_empty(),
            "setup must drop the saved search so its row is visible"
        );
        accessible_frame(&ctx, &mut app, vec![]);
        assert!(
            ctx.memory(|memory| memory.has_focus(egui::Id::new("personal-web-client-id"))),
            "the Client ID field takes focus once its row is visible"
        );
        app.backend.shutdown();
    }

    fn settings_text(ctx: &egui::Context, app: &mut App, query: &str) -> Vec<String> {
        ctx.data_mut(|data| {
            data.insert_temp(egui::Id::new("settings-filter"), query.to_owned());
        });
        view_frame(ctx, app, vec![], crate::ui::settings::show);
        view_frame(ctx, app, vec![], crate::ui::settings::show)
            .into_iter()
            .map(|(text, _)| text)
            .collect()
    }

    #[test]
    fn storage_shows_measured_sizes_and_refreshes_after_clearing() {
        use crate::storage::Size;
        let (ctx, mut app) = accessible_app("storage-sizes");
        std::fs::create_dir_all(&app.dirs.state).unwrap();
        std::fs::create_dir_all(app.dirs.art_cache_dir()).unwrap();
        std::fs::create_dir_all(app.dirs.audio_cache_dir().join("nested")).unwrap();
        std::fs::write(app.dirs.art_cache_dir().join("sample"), [0; 13]).unwrap();
        std::fs::write(app.dirs.audio_cache_dir().join("nested/sample"), [0; 27]).unwrap();
        app.plays.record(
            track(0),
            jiff::Timestamp::now(),
            None,
            std::time::Duration::ZERO,
            0,
        );
        let history = serde_json::to_vec(app.plays.plays()).unwrap();
        let history_size = history.len() as u64;
        std::fs::write(app.dirs.history_file(), history).unwrap();
        let wait = |app: &mut App, expected: [Size; 3]| {
            let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
            loop {
                let text = settings_text(&ctx, app, "Storage");
                if app.storage_usage.sizes == expected {
                    break text;
                }
                assert!(
                    std::time::Instant::now() < deadline,
                    "storage scan timed out: expected {expected:?}, got {:?}",
                    app.storage_usage.sizes
                );
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
        };
        let text = wait(
            &mut app,
            [Size::Bytes(13), Size::Bytes(27), Size::Bytes(history_size)],
        );
        for label in [
            "Artwork cache · 13 B".to_owned(),
            "Audio cache · 27 B".to_owned(),
            format!(
                "Play history · {}",
                crate::storage::format_bytes(history_size)
            ),
        ] {
            assert!(text.iter().any(|text| text == &label), "{text:?}");
        }
        // Run the real action handler without drawing the rest of the app,
        // whose demo covers would download and refill the cache under test.
        app.apply(Action::ClearArtCache, &ctx);
        wait(
            &mut app,
            [Size::Bytes(0), Size::Bytes(27), Size::Bytes(history_size)],
        );
        app.apply(Action::ClearPlayHistory, &ctx);
        wait(&mut app, [Size::Bytes(0), Size::Bytes(27), Size::Bytes(2)]);
        assert!(app.plays.is_empty());
        app.apply(Action::ClearAudioCache, &ctx);
        assert!(app.clearing_audio_cache);
        let text = settings_text(&ctx, &mut app, "Storage");
        assert!(text.iter().any(|text| text == "Clearing…"));
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
        while app.clearing_audio_cache {
            app.background_frame(&ctx);
            assert!(
                std::time::Instant::now() < deadline,
                "audio clear timed out"
            );
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        wait(&mut app, [Size::Bytes(0), Size::Bytes(0), Size::Bytes(2)]);
        app.backend.shutdown();
    }

    /// `wmp-skin=` pointed at the real skins folder must leave it whole: it
    /// once truncated a skin by copying it through a link onto itself.
    #[cfg(unix)]
    #[test]
    fn placing_a_demo_skin_never_writes_through_a_link_or_onto_its_source() {
        use std::os::unix::fs::symlink;
        let root = std::env::temp_dir().join(format!("spotifast-demo-skin-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let real = root.join("real");
        std::fs::create_dir_all(&real).unwrap();
        let skin = real.join("skin.wmz");
        std::fs::write(&skin, b"the skin").unwrap();
        let read = |path: &std::path::Path| std::fs::read(path).unwrap();

        // A plain copy, and the source stays put.
        let plain = root.join("plain/skins");
        assert_eq!(place_skin(&skin, &plain).unwrap(), "skin.wmz");
        assert_eq!(read(&plain.join("skin.wmz")), b"the skin");

        // The folder the skin is already in: nothing to write.
        assert_eq!(place_skin(&skin, &real).unwrap(), "skin.wmz");
        assert_eq!(read(&skin), b"the skin");

        // A linked skins folder is refused, even though the source is there.
        let linked = root.join("linked");
        std::fs::create_dir_all(&linked).unwrap();
        symlink(&real, linked.join("skins")).unwrap();
        assert!(place_skin(&skin, &linked.join("skins")).is_err());
        assert_eq!(read(&skin), b"the skin");

        // So is a linked config folder above it.
        symlink(&root, root.join("config")).unwrap();
        assert!(place_skin(&skin, &root.join("config/real")).is_err());
        assert_eq!(read(&skin), b"the skin");

        // A link where the copy goes is replaced; what it points at is not
        // touched, however that file is reached.
        let other = root.join("other.wmz");
        std::fs::write(&other, b"another skin").unwrap();
        let folder = root.join("links");
        std::fs::create_dir_all(&folder).unwrap();
        symlink(&other, folder.join("skin.wmz")).unwrap();
        assert_eq!(place_skin(&skin, &folder).unwrap(), "skin.wmz");
        assert_eq!(read(&other), b"another skin");
        assert!(
            !std::fs::symlink_metadata(folder.join("skin.wmz"))
                .unwrap()
                .file_type()
                .is_symlink()
        );

        // A link back to the source itself: nothing to write.
        let looped = root.join("looped");
        std::fs::create_dir_all(&looped).unwrap();
        symlink(&skin, looped.join("skin.wmz")).unwrap();
        assert_eq!(place_skin(&skin, &looped).unwrap(), "skin.wmz");
        assert_eq!(read(&skin), b"the skin");

        // A hard link shares the source's contents; it is replaced too.
        let hard = root.join("hard");
        std::fs::create_dir_all(&hard).unwrap();
        std::fs::hard_link(&skin, hard.join("skin.wmz")).unwrap();
        assert_eq!(place_skin(&skin, &hard).unwrap(), "skin.wmz");
        assert_eq!(read(&skin), b"the skin");
        assert_eq!(read(&hard.join("skin.wmz")), b"the skin");

        let _ = std::fs::remove_dir_all(root);
    }

    /// The Recycling bin page lists what the bin keeps, newest first, read
    /// from its folder, with Restore and Delete from bin on each; its
    /// buttons ask before deleting anything.
    #[test]
    fn the_recycling_bin_page_lists_kept_playlists_and_asks_before_deleting() {
        use crate::model::{Dialog, SettingsCategory};
        use crate::recycle_bin::{Entry, Song, Spot};
        let (ctx, mut app) = accessible_app("settings-recycling-bin");
        let dir = app.dirs.recycle_bin_dir("demo");
        let older = Entry {
            id: "old".into(),
            account: "demo".into(),
            uri: "spotify:playlist:old".into(),
            name: "Morning walk".into(),
            deleted_at: 1_700_000_000,
            ..Entry::default()
        };
        let newer = Entry {
            id: "new".into(),
            account: "demo".into(),
            uri: "spotify:playlist:new".into(),
            name: "Road songs".into(),
            songs: vec![
                Song {
                    uri: "spotify:track:a".into(),
                    ..Song::default()
                },
                Song {
                    uri: "spotify:local:x:y:z:1".into(),
                    is_local: true,
                    ..Song::default()
                },
            ],
            place: Spot {
                folder: Some("f1".into()),
                folder_name: Some("Gym".into()),
                previous: None,
            },
            deleted_at: 1_700_100_000,
            cover: true,
            ..Entry::default()
        };
        crate::recycle_bin::keep(&dir, "old-1", &older, None).unwrap();
        crate::recycle_bin::keep(&dir, "new-1", &newer, Some(&[1, 2, 3])).unwrap();
        // Another account's copy in its own folder is never listed here.
        let theirs = Entry {
            id: "theirs".into(),
            account: "someone-else".into(),
            name: "Not yours".into(),
            deleted_at: 1_700_200_000,
            ..Entry::default()
        };
        crate::recycle_bin::keep(
            &app.dirs.recycle_bin_dir("someone-else"),
            "theirs-1",
            &theirs,
            None,
        )
        .unwrap();
        app.apply(
            crate::model::Action::SetSettingsCategory(SettingsCategory::RecyclingBin),
            &ctx,
        );
        app.open(Page::Settings);
        // The folder is read on another thread.
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
        while app.recycle_bin.len() < 2 {
            assert!(std::time::Instant::now() < deadline, "the bin was not read");
            app.background_frame(&ctx);
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        let names: Vec<&str> = app.recycle_bin.iter().map(|shown| shown.name.as_str()).collect();
        assert_eq!(names, ["Road songs", "Morning walk"]);
        assert!(app.recycle_bin[0].cover.is_some());

        let text = settings_text(&ctx, &mut app, "");
        for wanted in [
            "Recycling bin",
            "Keep deleted playlists forever",
            "Empty recycling bin",
            "Road songs",
            "Morning walk",
            "Restore",
            "Delete from bin",
        ] {
            assert!(text.iter().any(|text| text == wanted), "{wanted} in {text:?}");
        }
        assert!(
            text.iter()
                .any(|text| text.contains("2 songs") && text.contains("In Gym")),
            "{text:?}"
        );
        assert_eq!(text.iter().filter(|text| *text == "Restore").count(), 2);

        // A search finds one playlist by name.
        let found = settings_text(&ctx, &mut app, "morning");
        assert!(found.iter().any(|text| text == "Morning walk"));
        assert!(!found.iter().any(|text| text == "Road songs"));

        // Delete from bin and Empty ask first.
        settings_text(&ctx, &mut app, "");
        let painted = view_frame(&ctx, &mut app, vec![], crate::ui::settings::show);
        let delete = painted
            .iter()
            .find(|(text, _)| text == "Delete from bin")
            .unwrap()
            .1
            .center();
        app.actions.clear();
        view_frame(
            &ctx,
            &mut app,
            pointer_click(delete, egui::PointerButton::Primary),
            crate::ui::settings::show,
        );
        assert!(app.actions.iter().any(|action| matches!(
            action,
            crate::model::Action::ShowDialog(Dialog::ConfirmDeleteFromBin { key, id, .. })
                if key == "new-1" && id == "new"
        )));
        // Not while it is being put back, also with its answer late: the
        // copy stays until that is done (round 178 second review).
        let shown = app.recycle_bin[0].clone();
        app.ask_restore("new-1", shown);
        let painted = view_frame(&ctx, &mut app, vec![], crate::ui::settings::show);
        let delete_now = painted
            .iter()
            .find(|(text, _)| text == "Delete from bin")
            .unwrap()
            .1
            .center();
        app.actions.clear();
        view_frame(
            &ctx,
            &mut app,
            pointer_click(delete_now, egui::PointerButton::Primary),
            crate::ui::settings::show,
        );
        assert!(
            !app.actions.iter().any(|action| matches!(
                action,
                crate::model::Action::ShowDialog(Dialog::ConfirmDeleteFromBin { .. })
            )),
            "{:?}",
            app.actions
        );
        app.restoring.clear();
        let painted = view_frame(&ctx, &mut app, vec![], crate::ui::settings::show);
        // The row's title says it too; the button is the last.
        let empty = painted
            .iter()
            .rfind(|(text, _)| text == "Empty recycling bin")
            .unwrap()
            .1
            .center();
        app.actions.clear();
        view_frame(
            &ctx,
            &mut app,
            pointer_click(empty, egui::PointerButton::Primary),
            crate::ui::settings::show,
        );
        assert!(app.actions.iter().any(|action| matches!(
            action,
            crate::model::Action::ShowDialog(Dialog::ConfirmEmptyBin { keys, restoring: 0 })
                if keys == &["new-1", "old-1"]
        )));
        assert!(!text.iter().any(|text| text == "Not yours"));

        // Emptying deletes the files.
        app.actions.clear();
        app.apply(
            crate::model::Action::DeleteFromBin(vec!["old-1".into(), "new-1".into()]),
            &ctx,
        );
        assert!(app.recycle_bin.is_empty());
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
        while std::fs::read_dir(&dir).unwrap().next().is_some() {
            assert!(std::time::Instant::now() < deadline, "the bin was not emptied");
            app.background_frame(&ctx);
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        let text = settings_text(&ctx, &mut app, "");
        assert!(text.iter().any(|text| text == "The recycling bin is empty"));
        assert!(!text.iter().any(|text| text == "Empty recycling bin"));
        app.backend.shutdown();
    }

    /// Keeps copies in the demo account's recycling bin and waits until the
    /// Recycling bin page lists them.
    fn bin_with(ctx: &egui::Context, app: &mut App, copies: &[(&str, &str)]) {
        use crate::model::SettingsCategory;
        let dir = app.dirs.recycle_bin_dir("demo");
        for (index, (id, name)) in copies.iter().enumerate() {
            let entry = crate::recycle_bin::Entry {
                id: (*id).into(),
                account: "demo".into(),
                uri: format!("spotify:playlist:{id}"),
                name: (*name).into(),
                deleted_at: 1_700_000_000 + index as i64,
                ..crate::recycle_bin::Entry::default()
            };
            crate::recycle_bin::keep(&dir, &format!("{id}-1"), &entry, None).unwrap();
        }
        app.apply(
            crate::model::Action::SetSettingsCategory(SettingsCategory::RecyclingBin),
            ctx,
        );
        app.open(Page::Settings);
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
        while app.recycle_bin.len() < copies.len() {
            assert!(std::time::Instant::now() < deadline, "the bin was not read");
            app.background_frame(ctx);
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
    }

    /// Round 176's phone pictures: at a phone's width a bin row's buttons
    /// go under its words, never over them. Wide, they stay beside them.
    #[test]
    fn the_recycling_bin_rows_put_their_buttons_under_the_words_when_narrow() {
        let (ctx, mut app) = accessible_app("settings-recycling-bin-narrow");
        bin_with(&ctx, &mut app, &[("walk", "Morning walk")]);
        settings_text(&ctx, &mut app, "");
        for (width, stacked) in [(360.0, true), (1280.0, false)] {
            let size = egui::vec2(width, 2200.0);
            view_frame_sized(&ctx, &mut app, vec![], crate::ui::settings::show, size);
            let painted = view_frame_sized(&ctx, &mut app, vec![], crate::ui::settings::show, size);
            let find = |wanted: &str| {
                painted
                    .iter()
                    .find(|(text, _)| text == wanted)
                    .map(|(_, rect)| *rect)
                    .unwrap_or_else(|| panic!("{wanted:?} at {width}: {painted:?}"))
            };
            let name = find("Morning walk");
            let restore = find("Restore");
            let delete = find("Delete from bin");
            assert!(restore.right() < delete.left(), "Restore first at {width}");
            assert!(delete.right() <= width, "on screen at {width}");
            for button in [restore, delete] {
                assert_eq!(
                    button.top() >= name.bottom(),
                    stacked,
                    "{width}: {name:?} {button:?}"
                );
                for (text, rect) in &painted {
                    if text != "Restore" && text != "Delete from bin" {
                        assert!(
                            !rect.intersects(button),
                            "{text:?} under a button at {width}: {rect:?} {button:?}"
                        );
                    }
                }
            }
        }
        app.backend.shutdown();
    }

    /// Round 176: Empty recycling bin while a copy is being restored counts
    /// only what goes, and says the rest stays. With every copy being
    /// restored there is nothing to empty, and it says so.
    #[cfg(feature = "demo")]
    #[test]
    fn emptying_the_bin_counts_only_the_copies_that_go() {
        use crate::model::Dialog;
        let (ctx, mut app) = accessible_app("settings-recycling-bin-restoring");
        bin_with(
            &ctx,
            &mut app,
            &[("walk", "Morning walk"), ("road", "Road songs")],
        );
        let press_empty = |app: &mut App| {
            settings_text(&ctx, app, "");
            let painted = view_frame(&ctx, app, vec![], crate::ui::settings::show);
            let empty = painted
                .iter()
                .rfind(|(text, _)| text == "Empty recycling bin")
                .unwrap()
                .1
                .center();
            app.actions.clear();
            view_frame(
                &ctx,
                app,
                pointer_click(empty, egui::PointerButton::Primary),
                crate::ui::settings::show,
            );
            let asked = app.actions.iter().find_map(|action| match action {
                crate::model::Action::ShowDialog(dialog @ Dialog::ConfirmEmptyBin { .. }) => {
                    Some(dialog.clone())
                }
                _ => None,
            });
            asked.expect("the question")
        };
        let shown = |app: &App, key: &str| {
            app.recycle_bin
                .iter()
                .find(|shown| shown.key == key)
                .cloned()
                .unwrap()
        };
        let road = shown(&app, "road-1");
        app.ask_restore("road-1", road);
        let dialog = press_empty(&mut app);
        assert!(
            matches!(&dialog, Dialog::ConfirmEmptyBin { keys, restoring: 1 } if keys == &["walk-1"]),
            "{dialog:?}"
        );
        app.dialog = Some(dialog);
        painted_texts(&ctx, &mut app);
        let texts = painted_texts(&ctx, &mut app);
        assert!(
            texts.iter().any(|text| text
                == "Sirensong's copy of 1 playlist will be deleted. This cannot be undone. \
                    Any playlist being restored stays in the recycling bin."),
            "{texts:?}"
        );
        assert!(texts.iter().any(|text| text == "Empty the recycling bin?"));

        app.dialog = None;
        // One whose answer is late stays too (round 178 review): it may
        // still be going.
        let walk = shown(&app, "walk-1");
        app.ask_restore("walk-1", walk);
        let late = std::time::Instant::now() + crate::app::BIN_ANSWER_WAIT * 2;
        app.expire_bin_waits(late);
        assert!(app.restoring["walk-1"].late);
        let dialog = press_empty(&mut app);
        assert!(
            matches!(&dialog, Dialog::ConfirmEmptyBin { keys, restoring: 2 } if keys.is_empty()),
            "{dialog:?}"
        );
        app.dialog = Some(dialog);
        painted_texts(&ctx, &mut app);
        let texts = painted_texts(&ctx, &mut app);
        for wanted in [
            "Nothing to empty yet",
            "Every playlist in the recycling bin is being restored, so there is nothing to delete yet.",
            "OK",
        ] {
            assert!(
                texts.iter().any(|text| text == wanted),
                "{wanted}: {texts:?}"
            );
        }
        assert!(!texts.iter().any(|text| text == "Empty the recycling bin?"));
        assert!(!texts.iter().any(|text| text.contains("0 playlists")));
        app.backend.shutdown();
    }

    /// Round 176: the demo answers the recycling bin on this computer. A
    /// playlist deleted goes into the bin and out of the Library; restored,
    /// it comes back and its copy goes. Nothing is asked of Spotify.
    #[test]
    fn the_demo_answers_the_recycling_bin_itself() {
        let (ctx, mut app) = accessible_app("demo-recycling-bin");
        let dir = app.dirs.recycle_bin_dir("demo");
        let listed = |app: &App, id: &str| {
            app.library
                .playlists
                .get()
                .is_some_and(|playlists| playlists.iter().any(|playlist| playlist.id == id))
        };
        let id = app.library.playlists.get().expect("the demo's playlists")[0]
            .id
            .clone();
        app.apply(crate::model::Action::DeletePlaylist(id.clone()), &ctx);
        assert!(!listed(&app, &id));
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
        while !app
            .toasts
            .iter()
            .any(|toast| toast.message == "Moved to the recycling bin")
        {
            assert!(
                std::time::Instant::now() < deadline,
                "no answer: {:?}",
                app.toasts
                    .iter()
                    .map(|toast| &toast.message)
                    .collect::<Vec<_>>()
            );
            app.background_frame(&ctx);
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        assert!(!listed(&app, &id), "out of the Library");
        let kept: Vec<_> = std::fs::read_dir(&dir).unwrap().flatten().collect();
        assert!(!kept.is_empty(), "a copy kept");
        let key = app
            .recycle_bin
            .iter()
            .find(|shown| shown.id == id)
            .map(|shown| shown.key.clone())
            .expect("listed in the bin");

        app.apply(crate::model::Action::RestoreFromBin(key.clone()), &ctx);
        assert!(app.restoring.contains_key(&key));
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
        while app.restoring.contains_key(&key) || !listed(&app, &id) {
            assert!(
                std::time::Instant::now() < deadline,
                "not restored: {:?}",
                app.toasts
                    .iter()
                    .map(|toast| &toast.message)
                    .collect::<Vec<_>>()
            );
            app.background_frame(&ctx);
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        assert!(!app.recycle_bin.iter().any(|shown| shown.key == key));
        assert!(
            !app.toasts
                .iter()
                .any(|toast| matches!(toast.kind, crate::model::ToastKind::Error)),
            "{:?}",
            app.toasts
                .iter()
                .map(|toast| &toast.message)
                .collect::<Vec<_>>()
        );
        app.backend.shutdown();
    }

    /// Round 174's phone pictures: on a phone the Colors page's rows are
    /// the page's own, with no list scrolling inside it to keep a drag.
    /// The round 178 review: in a page shorter than its rows, only the
    /// rows in view are drawn, and the page is as tall as with all of them.
    #[cfg(feature = "demo")]
    #[test]
    fn the_colors_page_has_no_list_of_its_own_to_scroll_on_a_phone() {
        fn items(app: &mut App, ui: &mut egui::Ui) {
            let page = crate::ui::colours::page_rows(app, ui.ctx());
            let top = ui.cursor().min.y;
            crate::ui::colours::items(app, ui, &page);
            let height = ui.cursor().min.y - top;
            ui.ctx().data_mut(|data| {
                data.insert_temp(egui::Id::new("test-colour-rows-height"), height)
            });
        }
        let (ctx, mut app) = accessible_app("colours-phone");
        apply_flags(&mut app, None, Some("folders"));
        let rows = crate::ui::colours::rows(&app).len() as f32;
        assert!(rows * 40.0 > 470.0, "enough rows to scroll: {rows}");
        let size = egui::vec2(400.0, 900.0);
        let height = |app: &mut App| {
            view_frame_sized(&ctx, app, vec![], items, size);
            view_frame_sized(&ctx, app, vec![], items, size);
            ctx.data(|data| data.get_temp::<f32>(egui::Id::new("test-colour-rows-height")))
                .unwrap()
        };
        app.phone = false;
        let computer = height(&mut app);
        assert!(computer <= 460.0, "a list of its own: {computer}");
        app.phone = true;
        let phone = height(&mut app);
        assert!(
            phone >= rows * 40.0 - 5.0,
            "every row in the page: {phone} for {rows}"
        );

        // A page that shows a few rows at a time, as a phone's does.
        fn page(app: &mut App, ui: &mut egui::Ui) {
            egui::ScrollArea::vertical()
                .id_salt("test-colours-page")
                .max_height(240.0)
                .show(ui, |ui| items(app, ui));
        }
        let names: Vec<String> = crate::ui::colours::rows(&app)
            .into_iter()
            .map(|row| row.name)
            .collect();
        ctx.data_mut(|data| data.remove::<f32>(egui::Id::new("test-colour-rows-height")));
        view_frame_sized(&ctx, &mut app, vec![], page, size);
        let painted = view_frame_sized(&ctx, &mut app, vec![], page, size);
        let drawn: Vec<&(String, egui::Rect)> = painted
            .iter()
            .filter(|(text, _)| names.contains(text))
            .collect();
        assert!(!drawn.is_empty(), "the rows in view are drawn");
        assert!(
            drawn.len() < names.len() && drawn.len() <= 8,
            "only those: {} of {}",
            drawn.len(),
            names.len()
        );
        let bottom = drawn
            .iter()
            .map(|(_, rect)| rect.top())
            .fold(f32::MIN, f32::max);
        assert!(bottom < 240.0 + 40.0, "none far below the view: {bottom}");
        let scrolled = ctx
            .data(|data| data.get_temp::<f32>(egui::Id::new("test-colour-rows-height")))
            .unwrap();
        assert!(
            (scrolled - phone).abs() < 0.5,
            "as tall with only some drawn: {scrolled} and {phone}"
        );
        app.backend.shutdown();
    }

    /// The equalizer's labels as painted at `width`, in slider order.
    fn equalizer_labels(
        ctx: &egui::Context,
        app: &mut App,
        width: f32,
    ) -> Vec<(String, egui::Rect)> {
        let mut labels = vec!["Pre".to_string()];
        labels.extend(crate::eq::BANDS.iter().map(|hz| {
            if *hz >= 1000.0 {
                format!("{}K", (hz / 1000.0).round() as u32)
            } else {
                format!("{}", hz.round() as u32)
            }
        }));
        let size = egui::vec2(width, 3000.0);
        settings_text(ctx, app, "Equalizer");
        view_frame_sized(ctx, app, vec![], crate::ui::settings::show, size);
        let painted = view_frame_sized(ctx, app, vec![], crate::ui::settings::show, size);
        labels
            .into_iter()
            .map(|label| {
                let rect = painted
                    .iter()
                    .rfind(|(text, _)| *text == label)
                    .map(|(_, rect)| *rect)
                    .unwrap_or_else(|| panic!("{label} at {width}: {painted:?}"));
                (label, rect)
            })
            .collect()
    }

    /// Round 174's phone pictures: the equalizer's sliders fit a phone's
    /// width, their labels apart. The round 178 review: every slider in a
    /// row starts at the same top, on a computer and on a phone, so their
    /// labels under them do too.
    #[test]
    fn the_equalizer_fits_a_phone() {
        let (ctx, mut app) = accessible_app("equalizer-phone");
        app.settings.settings_search_in_topbar = false;
        app.settings.eq_on = true;
        for phone in [false, true] {
            app.phone = phone;
            // Narrower than a phone, the page runs off the screen anyway;
            // `eq_fit`'s own test has those widths.
            for width in [320.0, 360.0, 412.0, 1280.0] {
                let labels = equalizer_labels(&ctx, &mut app, width);
                for (label, rect) in &labels {
                    assert!(
                        rect.left() >= 0.0 && rect.right() <= width,
                        "{label} at {width}: {rect:?}"
                    );
                }
                for (a, (_, first)) in labels.iter().enumerate() {
                    for (_, second) in &labels[a + 1..] {
                        assert!(!first.intersects(*second), "{width}: {first:?} {second:?}");
                    }
                }
                // A row goes on rightwards; the next starts back at the left.
                let mut rows = 1;
                for pair in labels.windows(2) {
                    let ((_, before), (label, after)) = (&pair[0], &pair[1]);
                    if after.left() < before.left() {
                        rows += 1;
                        assert!(after.top() > before.bottom(), "{label} at {width}");
                    } else {
                        assert!(
                            (after.top() - before.top()).abs() < 0.5,
                            "{label} at {width}, phone {phone}: {after:?} after {before:?}"
                        );
                    }
                }
                assert_eq!(rows, 1, "one row at {width}");
            }
        }
        app.backend.shutdown();
    }

    /// Round 178 review: on a phone a slider takes a drag only near its
    /// track, so a swipe between two of them leaves both alone and the
    /// page can scroll; on its track it still moves. A computer's sliders
    /// take a drag across their width, as before.
    #[test]
    fn a_swipe_between_the_equalizer_sliders_on_a_phone_moves_neither() {
        fn drag(from: egui::Pos2) -> Vec<Vec<egui::Event>> {
            let to = |dy: f32| from + egui::vec2(0.0, dy);
            let button = |pos, pressed| egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: egui::Modifiers::NONE,
            };
            vec![
                vec![egui::Event::PointerMoved(from), button(from, true)],
                vec![egui::Event::PointerMoved(to(15.0))],
                vec![egui::Event::PointerMoved(to(30.0))],
                vec![egui::Event::PointerMoved(to(45.0)), button(to(45.0), false)],
                vec![egui::Event::PointerGone],
            ]
        }
        let (ctx, mut app) = accessible_app("equalizer-swipe");
        app.settings.settings_search_in_topbar = false;
        app.settings.eq_on = true;
        let width = 360.0;
        let moved = |app: &mut App, from: egui::Pos2| {
            app.actions.clear();
            for events in drag(from) {
                view_frame_sized(
                    &ctx,
                    app,
                    events,
                    crate::ui::settings::show,
                    egui::vec2(width, 3000.0),
                );
            }
            app.actions
                .iter()
                .any(|action| matches!(action, Action::SetEqBand(..) | Action::SetEqPreamp(_)))
        };
        for phone in [true, false] {
            app.phone = phone;
            let labels = equalizer_labels(&ctx, &mut app, width);
            let (one, two) = (labels[1].1, labels[2].1);
            // Halfway up the sliders, over the track and between two.
            let y = one.top() - 60.0;
            let track = egui::pos2(one.center().x, y);
            let between = egui::pos2((one.center().x + two.center().x) / 2.0, y);
            assert!(moved(&mut app, track), "on its track, phone {phone}");
            assert_eq!(
                moved(&mut app, between),
                !phone,
                "between two, phone {phone}"
            );
        }
        app.backend.shutdown();
    }

    /// Round 174's phone pictures: the Device name row says phone on a phone.
    #[test]
    fn the_device_name_row_says_phone_on_a_phone() {
        let (ctx, mut app) = accessible_app("device-name-phone");
        app.settings.settings_search_in_topbar = false;
        for (phone, wanted) in [
            (true, "How this phone appears in Spotify Connect."),
            (false, "How this computer appears in Spotify Connect."),
        ] {
            app.phone = phone;
            let text = settings_text(&ctx, &mut app, "Device name");
            assert!(text.iter().any(|text| text == wanted), "{wanted}: {text:?}");
        }
        app.backend.shutdown();
    }

    /// A Windows Media Player skin is listed under its own title, even from
    /// a `.zip`, and choosing one says what it lacks before it has loaded.
    #[test]
    fn the_mini_player_settings_give_each_kind_of_skin_its_own_source() {
        let (ctx, mut app) = accessible_app("settings-media-player-skin");
        let folder = app.dirs.skins_dir();
        std::fs::create_dir_all(&folder).unwrap();
        let archive = crate::skin::zip::write(&[(
            "chrome.wms",
            br#"<VIEW width="30" height="20"/>"#.as_slice(),
            false,
        )]);
        std::fs::write(folder.join("chrome.zip"), archive).unwrap();
        // The folder is listed on another thread.
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
        let mut text = settings_text(&ctx, &mut app, "Mini player");
        while !text.iter().any(|text| text == "chrome") {
            assert!(
                std::time::Instant::now() < deadline,
                "the skins were not listed: {text:?}"
            );
            std::thread::sleep(std::time::Duration::from_millis(5));
            text = settings_text(&ctx, &mut app, "Mini player");
        }
        let count = |wanted: &str| text.iter().filter(|text| *text == wanted).count();
        assert_eq!(count("Winamp"), 1);
        assert_eq!(count("Windows Media Player"), 1);
        assert_eq!(count("chrome"), 1);
        assert_eq!(count("Skin Museum"), 1);
        assert_eq!(count("Windows Media Player Skins Collection"), 1);
        // One folder holds both kinds, so one button opens it, on its own row.
        assert_eq!(count("Skins folder"), 1);
        assert_eq!(count("Open folder"), 1);
        let _ = std::fs::remove_dir_all(folder.parent().unwrap().parent().unwrap());
    }

    /// About leads with Sirensong's own name and what it is; the original's
    /// credit and license follow, small, at the end: the author's name opens
    /// their website and "Read the license" the license.
    #[test]
    fn the_about_card_credits_the_author() {
        let (ctx, mut app) = accessible_app("about-credit");
        settings_text(&ctx, &mut app, "Rust");
        let texts = view_frame(&ctx, &mut app, vec![], crate::ui::settings::show);
        let find = |wanted: &str| {
            texts
                .iter()
                .find(|(text, _)| text == wanted)
                .map(|(_, rect)| *rect)
                .unwrap_or_else(|| panic!("{wanted:?} in {texts:?}"))
        };
        let headline = find(&format!("Sirensong {}", crate::app::FORK_VERSION));
        let name = find(crate::ui::widgets::AUTHOR_NAME);
        let license = find("Read the license");
        assert!(headline.bottom() < name.top(), "the credit follows the headline");
        assert!(
            texts
                .iter()
                .any(|(text, _)| text.starts_with("Based on Spotifast ")),
            "{texts:?}"
        );
        assert!(
            !texts
                .iter()
                .any(|(text, _)| text.contains("Built with love")),
            "{texts:?}"
        );
        // Spotifast is named only in the credit, below Sirensong's own lines.
        for (text, rect) in &texts {
            if text.contains("Spotifast") {
                assert!(rect.top() >= name.top() - 1.0, "{text:?} above the credit");
            }
        }
        let click = |at: egui::Pos2| {
            vec![
                egui::Event::PointerMoved(at),
                egui::Event::PointerButton {
                    pos: at,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: egui::Modifiers::NONE,
                },
                egui::Event::PointerButton {
                    pos: at,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: egui::Modifiers::NONE,
                },
            ]
        };
        for (at, url) in [
            (name.center(), crate::ui::widgets::AUTHOR_URL.to_owned()),
            (license.center(), crate::ui::widgets::license_url()),
        ] {
            app.actions.clear();
            view_frame(&ctx, &mut app, click(at), crate::ui::settings::show);
            assert!(
                app.actions.iter().any(|action| matches!(
                    action,
                    Action::OpenUrl(opened) if *opened == url
                )),
                "{url}: {:?}",
                app.actions
            );
        }
        assert!(crate::ui::widgets::license_url().ends_with("/LICENSE"));
        app.backend.shutdown();
    }

    #[test]
    fn settings_search_finds_complete_descriptions_and_current_status() {
        let (ctx, mut app) = accessible_app("settings-search-text");
        for (query, row) in [
            ("without a cover", "Compact track list"),
            ("Ctrl+0", "Interface zoom"),
            ("Rust", "About"),
            ("another window has focus", "Full frame rate when unfocused"),
            ("reads many pages", "Ask before reading a lot from Spotify"),
        ] {
            let query = if cfg!(target_os = "macos") && query == "Ctrl+0" {
                "Cmd+0"
            } else {
                query
            };
            let text = settings_text(&ctx, &mut app, query);
            assert!(text.iter().any(|text| text == row), "{query}: {text:?}");
        }
        // fastframe-audio is the only output: Settings has no backend row.
        for query in ["Rodio", "ALSA", "PulseAudio"] {
            let text = settings_text(&ctx, &mut app, query);
            assert!(!text.iter().any(|text| text == "Audio output"), "{query}");
        }
        app.local_playback =
            crate::backend::LocalPlayback::Failed("Test connection failure".into());
        let text = settings_text(&ctx, &mut app, "connection failure");
        assert!(text.iter().any(|text| text == "Status: Unavailable"));
        app.backend.shutdown();
    }

    #[test]
    fn settings_search_never_shows_a_section_for_an_unavailable_row() {
        let (ctx, mut app) = accessible_app("settings-search-availability");
        let text = settings_text(&ctx, &mut app, "Show in taskbar");
        assert_eq!(text.iter().any(|text| text == "Mini player"), cfg!(windows));
        if !cfg!(windows) {
            assert!(text.iter().any(|text| text.starts_with("No settings for")));
        }
        app.demo_windows_controls = true;
        let text = settings_text(&ctx, &mut app, "Show in taskbar");
        assert!(text.iter().any(|text| text == "Mini player"));
        assert!(text.iter().any(|text| text == "Show in taskbar"));

        app.settings.web_client_id = None;
        app.web_app = None;
        let text = settings_text(&ctx, &mut app, "Sirensong registered");
        assert!(!text.iter().any(|text| text == "Account"));
        assert!(text.iter().any(|text| text.starts_with("No settings for")));
        app.settings.web_client_id = Some("test-client".into());
        app.web_app = Some("test-client".into());
        let text = settings_text(&ctx, &mut app, "Sirensong registered");
        assert!(text.iter().any(|text| text == "Sirensong registered"));
        app.backend.shutdown();
    }

    #[test]
    fn create_an_app_row_hides_once_the_personal_app_is_ready() {
        let (ctx, mut app) = accessible_app("settings-create-app");
        app.settings.web_client_id = None;
        app.web_app = None;
        let text = settings_text(&ctx, &mut app, "Account");
        assert!(text.iter().any(|text| text == "Register Sirensong"));

        app.settings.web_client_id = Some("test-client".into());
        let text = settings_text(&ctx, &mut app, "Account");
        assert!(text.iter().any(|text| text == "Register Sirensong"));
        assert!(text.iter().any(|text| text == "Authorize your Client ID"));

        app.web_app = Some("test-client".into());
        let text = settings_text(&ctx, &mut app, "Account");
        assert!(text.iter().any(|text| text == "Sirensong registered"));
        assert!(!text.iter().any(|text| text == "Register Sirensong"));
        assert!(!text.iter().any(|text| text == "Setup guide"));
        app.backend.shutdown();
    }

    #[test]
    fn settings_search_keeps_apply_available_after_a_playback_edit() {
        use egui::accesskit::{Action as AccessibleAction, Role};
        let (ctx, mut app) = accessible_app("settings-search-apply");
        app.open(Page::Settings);
        ctx.data_mut(|data| {
            data.insert_temp(egui::Id::new("settings-filter"), "normalize".to_string())
        });
        accessible_frame(&ctx, &mut app, vec![]);
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        let toggle = accessible_node(&tree, "Normalize volume", Role::CheckBox);
        accessible_frame(
            &ctx,
            &mut app,
            vec![accessible_action(toggle, AccessibleAction::Click, None)],
        );
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        accessible_node(&tree, "Apply and restart playback", Role::Button);
        app.backend.shutdown();
    }

    #[test]
    fn accessible_sliders_accept_keyboard_and_screen_reader_values() {
        use crate::ui::widgets::{SliderEvent, thin_slider};
        use egui::accesskit::{Action, ActionData, Role};
        let ctx = egui::Context::default();
        ctx.enable_accesskit();
        crate::theme::install(&ctx);
        let palette = crate::theme::Palette::dark();
        let mut value = 0.5;
        let mut render = |events| {
            let mut output = ctx.run_ui(
                egui::RawInput {
                    events,
                    ..Default::default()
                },
                |ui| {
                    if let SliderEvent::Committed(next) = thin_slider(
                        ui,
                        &palette,
                        egui::Id::new("test-volume"),
                        "Volume (%)",
                        value,
                        200.0,
                        Some(0.05),
                    ) {
                        value = next;
                    }
                },
            );
            output.textures_delta.clear();
            (value, output.platform_output.accesskit_update.unwrap())
        };
        let (_, tree) = render(vec![]);
        let slider = accessible_node(&tree, "Volume (%)", Role::Slider);
        render(vec![accessible_action(slider, Action::Focus, None)]);
        let (value, _) = render(vec![keyboard(egui::Key::ArrowRight, egui::Modifiers::NONE)]);
        assert!((value - 0.55).abs() < 0.001);
        let (value, tree) = render(vec![accessible_action(
            slider,
            Action::SetValue,
            Some(ActionData::NumericValue(35.0)),
        )]);
        assert!((value - 0.35).abs() < 0.001);
        let node = &tree.nodes.iter().find(|(id, _)| *id == slider).unwrap().1;
        assert!((node.numeric_value().unwrap() - 35.0).abs() < 0.001);
        assert_eq!(node.min_numeric_value(), Some(0.0));
        assert_eq!(node.max_numeric_value(), Some(100.0));
        let (value, _) = render(vec![accessible_action(
            slider,
            Action::SetValue,
            Some(ActionData::NumericValue(200.0)),
        )]);
        assert_eq!(value, 1.0);
        let (value, _) = render(vec![accessible_action(
            slider,
            Action::SetValue,
            Some(ActionData::NumericValue(f64::NAN)),
        )]);
        assert_eq!(value, 1.0);
    }

    #[test]
    fn accessible_switch_has_a_name_state_and_keyboard_activation() {
        use egui::accesskit::{Action, Role, Toggled};
        let ctx = egui::Context::default();
        ctx.enable_accesskit();
        crate::theme::install(&ctx);
        let palette = crate::theme::Palette::dark();
        let mut on = false;
        let mut render = |events| {
            let mut output = ctx.run_ui(
                egui::RawInput {
                    events,
                    ..Default::default()
                },
                |ui| {
                    crate::ui::widgets::switch(ui, &palette, "Autoplay", &mut on);
                },
            );
            output.textures_delta.clear();
            (on, output.platform_output.accesskit_update.unwrap())
        };
        let (_, tree) = render(vec![]);
        let switch = accessible_node(&tree, "Autoplay", Role::CheckBox);
        let node = &tree.nodes.iter().find(|(id, _)| *id == switch).unwrap().1;
        assert_eq!(node.toggled(), Some(Toggled::False));
        render(vec![accessible_action(switch, Action::Focus, None)]);
        let (on, tree) = render(vec![keyboard(egui::Key::Space, egui::Modifiers::NONE)]);
        assert!(on);
        let node = &tree.nodes.iter().find(|(id, _)| *id == switch).unwrap().1;
        assert_eq!(node.toggled(), Some(Toggled::True));
    }

    #[test]
    fn accessible_song_focus_survives_visible_row_changes_and_keeps_duplicates_distinct() {
        use crate::ui::widgets::{TrackRow, track_row};
        use egui::accesskit::{Action as AccessibleAction, Role};
        let (ctx, mut app) = accessible_app("rows");
        let item = app.queue.get().unwrap().queue[0].clone();
        let context = crate::model::RowContext::Uris(Arc::from(vec![item.uri().to_string(); 2]));
        let label = format!("Play {}, {}", item.name(), item.subtitle());
        let mut render = |first, events| {
            app.actions.clear();
            let mut output = ctx.run_ui(
                egui::RawInput {
                    events,
                    ..Default::default()
                },
                |ui| {
                    for index in first..2 {
                        track_row(
                            ui,
                            &mut app,
                            TrackRow {
                                index,
                                number: Some(index + 1),
                                item: &item,
                                context: &context,
                                show_cover: false,
                                show_album: false,
                                added_at: None,
                                added_by: None,
                                show_added_by: false,
                                show_plays: false,
                                compact: false,
                                thin: false,
                                shift: 0.0,
                                picked: false,
                                picked_songs: &[],
                                pickable: false,
                                picked_positions: &[],
                                position: None,
                                sync: None,
                                repeats: &[],
                            },
                        );
                    }
                },
            );
            output.textures_delta.clear();
            (
                output.platform_output.accesskit_update.unwrap(),
                app.actions.clone(),
            )
        };
        let (tree, _) = render(0, vec![]);
        let mut positioned_rows: Vec<_> = tree
            .nodes
            .iter()
            .filter(|(_, node)| node.label() == Some(label.as_str()) && node.role() == Role::Button)
            .map(|(id, node)| (*id, node.bounds().unwrap().y0))
            .collect();
        positioned_rows.sort_by(|a, b| a.1.total_cmp(&b.1));
        let rows: Vec<_> = positioned_rows.into_iter().map(|(id, _)| id).collect();
        assert_eq!(rows.len(), 2);
        assert_ne!(rows[0], rows[1]);
        render(
            0,
            vec![accessible_action(rows[1], AccessibleAction::Focus, None)],
        );
        let (tree, _) = render(1, vec![]);
        assert_eq!(
            accessible_node(&tree, &label, Role::Button),
            rows[1],
            "scrolling must not give a song another row's identity"
        );
        assert_eq!(tree.focus, rows[1]);
        let (_, actions) = render(1, vec![keyboard(egui::Key::Enter, egui::Modifiers::NONE)]);
        assert!(matches!(
            actions.as_slice(),
            [crate::model::Action::PlayFromRow { index: 1, .. }]
        ));
        let (tree, _) = render(1, vec![]);
        let more = accessible_node(&tree, "More", Role::Button);
        render(
            1,
            vec![accessible_action(more, AccessibleAction::Focus, None)],
        );
        let (tree, _) = render(1, vec![]);
        assert_eq!(
            tree.focus, more,
            "More must remain reachable after focus leaves the song row"
        );
        render(1, vec![keyboard(egui::Key::Enter, egui::Modifiers::NONE)]);
        // The menu's first frame only measures it, and egui keeps widgets it
        // has not shown out of the screen-reader tree.
        let (tree, _) = render(1, vec![]);
        assert!(
            tree.nodes
                .iter()
                .any(|(_, node)| node.label() == Some("Add to queue")),
            "the keyboard opens the song menu"
        );
        app.backend.shutdown();
    }

    #[test]
    fn accessible_tab_reaches_songs_beyond_the_visible_list() {
        use crate::ui::widgets::{TrackRow, track_row, virtual_rows};
        use egui::accesskit::{Action as AccessibleAction, Role};
        let (ctx, mut app) = accessible_app("scroll");
        let item = app.queue.get().unwrap().queue[0].clone();
        let context = crate::model::RowContext::Uris(Arc::from(vec![item.uri().to_string(); 20]));
        let label = format!("Play {}, {}", item.name(), item.subtitle());
        let mut reached_last = false;
        let mut render = |events| {
            let mut output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(700.0, 200.0),
                    )),
                    events,
                    ..Default::default()
                },
                |ui| {
                    egui::ScrollArea::vertical().animated(false).show(ui, |ui| {
                        virtual_rows(ui, 20, crate::theme::ROW_HEIGHT, |ui, index| {
                            if index == 19 && ui.cursor().top() < ui.clip_rect().bottom() {
                                reached_last = true;
                            }
                            track_row(
                                ui,
                                &mut app,
                                TrackRow {
                                    index,
                                    number: Some(index + 1),
                                    item: &item,
                                    context: &context,
                                    show_cover: false,
                                    show_album: false,
                                    added_at: None,
                                    added_by: None,
                                    show_added_by: false,
                                    show_plays: false,
                                    compact: false,
                                    thin: false,
                                    shift: 0.0,
                                    picked: false,
                                    picked_songs: &[],
                                    pickable: false,
                                    picked_positions: &[],
                                    position: None,
                                    sync: None,
                                    repeats: &[],
                                },
                            );
                        });
                    });
                },
            );
            output.textures_delta.clear();
            output.platform_output.accesskit_update.unwrap()
        };
        let tree = render(vec![]);
        let first = accessible_node(&tree, &label, Role::Button);
        render(vec![accessible_action(
            first,
            AccessibleAction::Focus,
            None,
        )]);
        for _ in 0..120 {
            render(vec![keyboard(egui::Key::Tab, egui::Modifiers::NONE)]);
        }
        assert!(
            reached_last,
            "Tab must scroll through the virtual list instead of trapping focus in its first visible rows"
        );
        app.backend.shutdown();
    }

    #[test]
    fn accessible_tab_reaches_cards_beyond_the_visible_grid() {
        use crate::ui::widgets::{CardCover, card, card_row_height, virtual_wrapped_cards};
        use egui::accesskit::{Action as AccessibleAction, Role};
        let (ctx, mut app) = accessible_app("card-grid");
        let mut reached_last = false;
        let mut render = |events| {
            let mut output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(400.0, 280.0),
                    )),
                    events,
                    ..Default::default()
                },
                |ui| {
                    egui::ScrollArea::vertical().animated(false).show(ui, |ui| {
                        let height = card_row_height(ui);
                        virtual_wrapped_cards(ui, 24, height, |ui, index| {
                            if index == 23 && ui.cursor().top() < ui.clip_rect().bottom() {
                                reached_last = true;
                            }
                            card(
                                ui,
                                &mut app,
                                None,
                                &format!("Album {index}"),
                                "Artist",
                                CardCover::default(),
                            );
                        });
                    });
                },
            );
            output.textures_delta.clear();
            output.platform_output.accesskit_update.unwrap()
        };
        let tree = render(vec![]);
        let first = accessible_node(&tree, "Album 0, Artist", Role::Button);
        render(vec![accessible_action(
            first,
            AccessibleAction::Focus,
            None,
        )]);
        for _ in 0..80 {
            render(vec![keyboard(egui::Key::Tab, egui::Modifiers::NONE)]);
        }
        assert!(
            reached_last,
            "Tab must scroll through the virtual card grid instead of trapping focus in its first visible row"
        );
        app.backend.shutdown();
    }

    #[test]
    fn accessible_playing_and_queued_copies_target_their_own_context() {
        use crate::model::RowContext;
        use crate::ui::widgets::{TrackRow, track_row};
        use egui::accesskit::{Action as AccessibleAction, Role};
        let (ctx, mut app) = accessible_app("queued-copy");
        let item = app.queue.get().unwrap().currently_playing.clone().unwrap();
        let contexts = [
            RowContext::Uris(Arc::from([item.uri().to_string()])),
            RowContext::Queue,
        ];
        let label = format!("Play {}, {}", item.name(), item.subtitle());
        let mut render = |events| {
            app.actions.clear();
            let mut output = ctx.run_ui(
                egui::RawInput {
                    events,
                    ..Default::default()
                },
                |ui| {
                    for context in &contexts {
                        track_row(
                            ui,
                            &mut app,
                            TrackRow {
                                index: 0,
                                number: Some(1),
                                item: &item,
                                context,
                                show_cover: false,
                                show_album: false,
                                added_at: None,
                                added_by: None,
                                show_added_by: false,
                                show_plays: false,
                                compact: false,
                                thin: false,
                                shift: 0.0,
                                picked: false,
                                picked_songs: &[],
                                pickable: false,
                                picked_positions: &[],
                                position: None,
                                sync: None,
                                repeats: &[],
                            },
                        );
                    }
                },
            );
            output.textures_delta.clear();
            (
                output.platform_output.accesskit_update.unwrap(),
                app.actions.clone(),
            )
        };
        let (tree, _) = render(vec![]);
        let mut rows: Vec<_> = tree
            .nodes
            .iter()
            .filter(|(_, node)| node.label() == Some(label.as_str()) && node.role() == Role::Button)
            .map(|(id, node)| (*id, node.bounds().unwrap().y0))
            .collect();
        rows.sort_by(|a, b| a.1.total_cmp(&b.1));
        assert_eq!(
            rows.len(),
            2,
            "the playing song and queued copy need separate controls"
        );
        let (_, actions) = render(vec![accessible_action(
            rows[1].0,
            AccessibleAction::Click,
            None,
        )]);
        assert!(matches!(
            actions.as_slice(),
            [crate::model::Action::PlayFromRow {
                context: RowContext::Queue,
                index: 0,
                ..
            }]
        ));
        let (_, actions) = render(vec![accessible_action(
            rows[0].0,
            AccessibleAction::Click,
            None,
        )]);
        assert!(matches!(
            actions.as_slice(),
            [crate::model::Action::PlayFromRow {
                context: RowContext::Uris(_),
                index: 0,
                ..
            }]
        ));
        app.backend.shutdown();
    }

    #[test]
    fn the_windows_taskbar_setting_keeps_its_choice_without_closing_settings() {
        use egui::accesskit::Role;
        let (ctx, mut app) = accessible_app("winamp-taskbar-setting");
        // The mini player's category.
        app.settings_category = crate::model::SettingsCategory::Look;
        app.open(Page::Settings);
        accessible_frame(&ctx, &mut app, vec![]);
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        if !cfg!(windows) {
            assert!(
                !tree
                    .nodes
                    .iter()
                    .any(|(_, node)| node.label() == Some("Show the mini player in taskbar"))
            );
        }
        app.demo_windows_controls = true;
        for _ in 0..4 {
            accessible_frame(&ctx, &mut app, vec![]);
        }
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        let control = accessible_node(&tree, "Show the mini player in taskbar", Role::CheckBox);
        accessible_frame(
            &ctx,
            &mut app,
            vec![accessible_action(
                control,
                egui::accesskit::Action::Click,
                None,
            )],
        );
        assert!(!app.settings.winamp_show_taskbar);
        assert!(!app.settings.winamp_window && !app.switch_intent);
        let path = app.dirs.config.join("winamp-taskbar-choice.json");
        app.settings.save(&path);
        app.settings = Settings::load(&path);
        assert!(!app.settings.winamp_show_taskbar);
        app.backend.shutdown();
    }

    /// Linux offers middle-click autoscroll as a switch that starts off and
    /// is saved; Windows always autoscrolls and macOS never does, so neither
    /// shows the row.
    #[test]
    fn the_linux_autoscroll_switch_starts_off_and_is_saved() {
        use egui::accesskit::{Role, Toggled};
        let (ctx, mut app) = accessible_app("autoscroll-setting");
        let text = settings_text(&ctx, &mut app, "Middle-click autoscroll");
        assert_eq!(
            text.iter().any(|text| text == "Appearance"),
            cfg!(target_os = "linux")
        );
        if !cfg!(target_os = "linux") {
            app.backend.shutdown();
            return;
        }
        app.open(Page::Settings);
        accessible_frame(&ctx, &mut app, vec![]);
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        let control = accessible_node(&tree, "Middle-click autoscroll", Role::CheckBox);
        let toggled = |tree: &egui::accesskit::TreeUpdate| {
            tree.nodes
                .iter()
                .find(|(id, _)| *id == control)
                .and_then(|(_, node)| node.toggled())
        };
        assert_eq!(toggled(&tree), Some(Toggled::False));
        assert!(!app.settings.middle_click_autoscroll);
        accessible_frame(
            &ctx,
            &mut app,
            vec![accessible_action(
                control,
                egui::accesskit::Action::Click,
                None,
            )],
        );
        assert!(app.settings.middle_click_autoscroll);
        let path = app.dirs.config.join("autoscroll-choice.json");
        app.settings.save(&path);
        app.settings = Settings::load(&path);
        assert!(app.settings.middle_click_autoscroll);
        app.backend.shutdown();
    }

    /// X11 can hide the mini player's taskbar entry, so it gets the same row
    /// and menu item as Windows; Wayland and macOS never show them.
    #[test]
    fn the_taskbar_setting_follows_the_window_backend() {
        let (ctx, mut app) = accessible_app("x11-taskbar-setting");
        app.taskbar_hiding_supported = true;
        let text = settings_text(&ctx, &mut app, "Show in taskbar");
        assert!(text.iter().any(|text| text == "Mini player"));
        assert!(text.iter().any(|text| text == "Show in taskbar"));

        app.taskbar_hiding_supported = false;
        let text = settings_text(&ctx, &mut app, "Show in taskbar");
        assert_eq!(text.iter().any(|text| text == "Mini player"), cfg!(windows));
        app.backend.shutdown();
    }

    /// The Queue panel drags down to a column of covers: its headings and
    /// titles give way, its close button stays; wider, they come back.
    #[test]
    fn the_queue_panel_narrows_to_its_covers() {
        let (ctx, mut app) = accessible_app("queue-covers-only");
        app.backend.shutdown();
        app.show_queue_panel = true;
        let size = egui::vec2(1280.0, 800.0);
        let painted = |app: &mut App, width: f32| {
            app.settings.queue_width = width;
            for _ in 0..3 {
                view_frame_sized(&ctx, app, vec![], App::frame_ui, size);
            }
            view_frame_sized(&ctx, app, vec![], App::frame_ui, size)
                .into_iter()
                .map(|(text, _)| text)
                .collect::<Vec<_>>()
        };
        let wide = painted(&mut app, 360.0);
        assert!(
            wide.iter()
                .any(|text| text == "Next up" || text == "Now playing"),
            "a wide queue names its sections: {wide:?}"
        );
        let narrow = painted(&mut app, 88.0);
        assert!(
            !narrow
                .iter()
                .any(|text| text == "Next up" || text == "Now playing" || text == "Queue"),
            "a column of covers has no headings: {narrow:?}"
        );
    }

    /// With **Keep the main window open**, the mini player opens and closes
    /// beside the main window, which is never replaced or closed for it.
    #[test]
    fn the_mini_player_can_open_beside_the_main_window() {
        let (ctx, mut app) = accessible_app("mini-beside");
        assert!(!app.settings.mini_player_beside, "in its place by default");
        app.settings.mini_player_beside = true;
        for open in [true, false, true] {
            app.apply(Action::ToggleWinampWindow, &ctx);
            assert_eq!(app.mini_beside, open);
            assert_eq!(app.mini_shown(), open);
            assert!(!app.settings.winamp_window, "the window is the main one");
            for _ in 0..3 {
                accessible_frame(&ctx, &mut app, vec![]);
            }
        }
        // Without viewports of its own, egui draws it into this window; both
        // are there.
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        for label in ["Back", "Settings"] {
            accessible_node(&tree, label, egui::accesskit::Role::Button);
        }
        // Turned off meanwhile, it still closes where it is.
        app.settings.mini_player_beside = false;
        app.apply(Action::ToggleWinampWindow, &ctx);
        assert!(!app.mini_beside && !app.settings.winamp_window);
        app.apply(Action::ToggleWinampWindow, &ctx);
        assert!(app.settings.winamp_window, "in its place again");
        app.backend.shutdown();
    }

    /// A playlist's place is written with the session, taken up by the next
    /// start, and held until the songs are there, however long that takes; a
    /// sign-out forgets it.
    #[test]
    fn a_playlists_place_is_kept_across_restarts() {
        let (ctx, mut app) = accessible_app("kept-place");
        let frames = |app: &mut App, count: usize| {
            for _ in 0..count {
                accessible_frame(&ctx, app, vec![]);
            }
        };
        app.open(Page::Playlist("pl1".into()));
        frames(&mut app, 4);
        let key = Page::Playlist("pl1".into()).encode();
        app.restore_scroll = Some((key.clone(), 700.0));
        frames(&mut app, 4);
        assert_eq!(app.page_offsets[&key], 700.0);
        app.page_offsets.insert("liked".into(), 0.0);
        app.offline = false;
        app.save_state();
        app.flush_files();
        let session = crate::settings::SessionState::load(&app.dirs.session_file());
        assert_eq!(session.page_offsets, [(key.clone(), 700.0)], "no tops");
        app.backend.shutdown();

        // The next start: the songs are long in coming.
        let (ctx, mut app) = accessible_app("kept-place-after");
        app.page_offsets = session.page_offsets.into_iter().collect();
        app.open(Page::Playlist("pl1".into()));
        let items = std::mem::take(&mut app.playlist_pages.get_mut("pl1").unwrap().items);
        for _ in 0..400 {
            accessible_frame(&ctx, &mut app, vec![]);
        }
        assert_eq!(app.page_offsets[&key], 700.0, "still meant to go there");
        app.playlist_pages.get_mut("pl1").unwrap().items = items;
        for _ in 0..6 {
            accessible_frame(&ctx, &mut app, vec![]);
        }
        assert_eq!(app.page_scroll.as_ref().unwrap().1, 700.0);
        assert!(app.scroll_return.is_none(), "free to scroll from there");
        app.apply(Action::SignOut, &ctx);
        assert!(app.page_offsets.is_empty());
        app.backend.shutdown();
    }

    /// A playlist's sort menu offers its own order reversed, which changes
    /// only what is shown: nothing is sent to Spotify, and choosing its own
    /// order again puts it back. Other pages have no such menu.
    #[test]
    fn a_playlists_sort_menu_reverses_its_own_order_in_view_only() {
        use egui::accesskit::{Action as AccessibleAction, Role};
        let (ctx, mut app) = accessible_app("playlist-sort-menu");
        app.open(Page::Playlist("pl1".into()));
        let page = Page::Playlist("pl1".into());
        let press = |app: &mut App, label: &str| {
            accessible_frame(&ctx, app, vec![]);
            let tree = accessible_frame(&ctx, app, vec![]);
            let id = accessible_node(&tree, label, Role::Button);
            accessible_frame(
                &ctx,
                app,
                vec![accessible_action(id, AccessibleAction::Click, None)],
            );
            accessible_frame(&ctx, app, vec![]);
        };
        let own: Vec<String> = app.playlist_pages["pl1"]
            .items
            .items
            .iter()
            .filter_map(|row| row.playable().map(|item| item.uri().to_string()))
            .collect();
        press(&mut app, "Order: Custom order");
        press(&mut app, "Reverse custom");
        assert_eq!(
            app.table_sorts.get(&page),
            Some(&crate::model::TableSort {
                column: crate::model::SortColumn::Index,
                ascending: false,
            })
        );
        let now: Vec<String> = app.playlist_pages["pl1"]
            .items
            .items
            .iter()
            .filter_map(|row| row.playable().map(|item| item.uri().to_string()))
            .collect();
        assert_eq!(now, own, "the playlist itself is as it was");
        assert_eq!(app.playlist_pages["pl1"].pending_writes, 0, "nothing sent");
        // The # heading reads it as its own reversal, and ends it.
        press(&mut app, "Order: Reverse custom");
        press(&mut app, "Title");
        assert_eq!(
            app.table_sorts[&page].column,
            crate::model::SortColumn::Title
        );
        press(&mut app, "Order: Title");
        press(&mut app, "Custom order");
        assert!(!app.table_sorts.contains_key(&page));
        app.open(Page::LikedSongs);
        accessible_frame(&ctx, &mut app, vec![]);
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        assert!(
            !tree.nodes.iter().any(|(_, node)| node
                .label()
                .is_some_and(|label| label.starts_with("Order: "))),
            "Liked Songs has no order of its own to reverse here"
        );
        app.backend.shutdown();
    }

    /// However narrow the panels leave the page, a playlist's filter, its sort
    /// menu and the button to its bottom cover none of its buttons and not
    /// each other, and the button to the bottom is in the middle of the gap
    /// between the buttons and the filter.
    #[test]
    fn a_narrow_playlists_filter_covers_no_button() {
        use egui::accesskit::Role;
        for liked in [false, true] {
            for width in [1000.0, 1060.0, 1120.0, 1240.0, 1500.0] {
                let name = format!("narrow-filter-{liked}-{width}");
                let (ctx, mut app) = accessible_app(&name);
                if liked {
                    app.open(Page::LikedSongs);
                } else {
                    app.open(Page::Playlist("pl1".into()));
                }
                app.show_queue_panel = true;
                let size = egui::vec2(width, 640.0);
                for _ in 0..4 {
                    sidebar_frame(&ctx, &mut app, size, vec![]);
                }
                let (tree, _) = sidebar_frame(&ctx, &mut app, size, vec![]);
                let rect = |node: &egui::accesskit::Node| {
                    let at = node.bounds().unwrap();
                    egui::Rect::from_min_max(
                        egui::pos2(at.x0 as f32, at.y0 as f32),
                        egui::pos2(at.x1 as f32, at.y1 as f32),
                    )
                };
                let bounds = |label: &str, role: Role| {
                    let id = accessible_node(&tree, label, role);
                    rect(&tree.nodes.iter().find(|(node, _)| *node == id).unwrap().1)
                };
                let panel = |id: &str| {
                    egui::PanelState::load(&ctx, egui::Id::new(id))
                        .unwrap()
                        .outer_rect
                };
                let (left, right) = (panel("sidebar").right(), panel("queue-panel").left());
                // The field's pill starts before its text, with its icon.
                let mut filter = bounds("Filter", Role::TextInput);
                filter.set_left(filter.left() - 28.0);
                let down = bounds("Jump to the bottom", Role::Button);
                let more = tree
                    .nodes
                    .iter()
                    .filter(|(_, node)| {
                        node.role() == Role::Button && node.label() == Some("More")
                    })
                    .map(|(_, node)| rect(node))
                    .filter(|at| at.left() > left && at.right() < right)
                    .min_by(|a, b| a.top().total_cmp(&b.top()))
                    .expect("More");
                let shuffle = tree
                    .nodes
                    .iter()
                    .filter(|(_, node)| {
                        node.role() == Role::Button
                            && node
                                .label()
                                .is_some_and(|label| label.starts_with("Shuffle"))
                    })
                    .map(|(_, node)| rect(node))
                    .filter(|at| at.left() > left && at.right() < right)
                    .min_by(|a, b| a.top().total_cmp(&b.top()))
                    .expect("Shuffle");
                let mut fields = vec![filter, down];
                let mut start = filter.left();
                if !liked {
                    let order = bounds("Order: Custom order", Role::Button);
                    start = start.min(order.left());
                    fields.push(order);
                }
                for (index, field) in fields.iter().enumerate() {
                    assert!(field.right() <= right, "{name}: inside the page");
                    for button in [shuffle, more] {
                        assert!(!field.intersects(button), "{name}: {field:?} {button:?}");
                    }
                    for other in &fields[index + 1..] {
                        assert!(!field.intersects(*other), "{name}: {field:?} {other:?}");
                    }
                }
                assert!((down.center().y - more.center().y).abs() < 1.5, "{name}: one row");
                // The filter on its own line leaves the whole rest of the row.
                let beside = (filter.center().y - more.center().y).abs() < 12.0;
                let end = if beside {
                    start
                } else {
                    right - crate::ui::widgets::PAGE_PADDING
                };
                let middle = (more.right() + end) / 2.0;
                assert!(
                    (down.center().x - middle).abs() < 10.0,
                    "{name}: {down:?} between {more:?} and {end}"
                );
                app.backend.shutdown();
            }
        }
    }

    /// Keep on this computer starts at Standard with nothing agreed to; another
    /// level asks again before anything goes by itself, and the first run's
    /// day is noted once.
    #[test]
    fn another_keep_level_asks_again_before_deleting() {
        use crate::settings::KeepLevel;
        use egui::accesskit::{Action as AccessibleAction, Role};
        let (ctx, mut app) = accessible_app("keep-level");
        assert_eq!(app.settings.keep_level, KeepLevel::Standard);
        assert!(!app.settings.keep_delete_unused, "not agreed to");
        // The first pass of a run notes the day, and only the first.
        assert_eq!(app.settings.keep_since, 0);
        app.note_keep_since();
        let since = app.settings.keep_since;
        assert!(since > 0, "counted from here");
        app.settings.keep_since = since - 100;
        app.note_keep_since();
        assert_eq!(app.settings.keep_since, since - 100, "once");
        app.settings.keep_since = since;
        accessible_frame(&ctx, &mut app, vec![]);
        app.apply(Action::DeleteUnusedCopies, &ctx);
        assert!(app.settings.keep_delete_unused, "agreed to by deleting once");
        app.apply(Action::SetKeepLevel(KeepLevel::Standard), &ctx);
        assert!(app.settings.keep_delete_unused, "the same level");

        app.settings_category = crate::model::SettingsCategory::System;
        app.open(Page::Settings);
        ctx.data_mut(|data| {
            data.insert_temp(
                egui::Id::new("settings-filter"),
                "Keep on this computer".to_owned(),
            );
        });
        accessible_frame(&ctx, &mut app, vec![]);
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        let everything = accessible_node(&tree, "Everything", Role::Button);
        accessible_frame(
            &ctx,
            &mut app,
            vec![accessible_action(everything, AccessibleAction::Click, None)],
        );
        assert_eq!(app.settings.keep_level, KeepLevel::Everything);
        assert!(!app.settings.keep_delete_unused, "asked again");
        assert_eq!(app.settings.keep_since, since, "still the first day");
        let saved: Settings =
            serde_json::from_str(&app.settings.encode().unwrap()).unwrap();
        assert_eq!(saved.keep_level, KeepLevel::Everything);
        app.backend.shutdown();
    }

    /// A long playlist has a button to its bottom above the songs, and one to
    /// its top in a band below the last, centred on the page. Going to the
    /// bottom shows the last song and that band, whatever the page has below;
    /// a list that fits, and other pages, have neither.
    #[test]
    fn a_long_playlist_has_buttons_to_its_ends() {
        use egui::accesskit::{Action as AccessibleAction, Role};
        for page in [Page::Playlist("pl1".into()), Page::LikedSongs] {
            let (ctx, mut app) = accessible_app(&format!("jump-buttons-{}", page.encode().len()));
            if page == Page::LikedSongs {
                // More than fits, whole.
                let liked = app.library.liked.items.clone();
                for _ in 0..4 {
                    app.library.liked.items.extend(liked.iter().cloned());
                }
                app.library.liked.total = Some(app.library.liked.items.len() as u32);
                app.library.liked.revision += 1;
            }
            app.open(page.clone());
            let find = |tree: &egui::accesskit::TreeUpdate, label: &str| {
                tree.nodes
                    .iter()
                    .find(|(_, node)| node.role() == Role::Button && node.label() == Some(label))
                    .map(|(id, node)| (*id, node.is_disabled(), node.bounds()))
            };
            let frames = |app: &mut App| {
                for _ in 0..4 {
                    accessible_frame(&ctx, app, vec![]);
                }
                accessible_frame(&ctx, app, vec![])
            };
            let press = |app: &mut App, label: &str| {
                let tree = frames(app);
                let (id, ..) = find(&tree, label).expect(label);
                accessible_frame(
                    &ctx,
                    app,
                    vec![accessible_action(id, AccessibleAction::Click, None)],
                );
                frames(app)
            };
            let at = |app: &App| app.page_scroll.as_ref().unwrap().1;
            let tree = frames(&mut app);
            assert_eq!(at(&app), 0.0);
            assert_eq!(
                find(&tree, "Jump to the bottom").map(|found| found.1),
                Some(false)
            );
            let tree = press(&mut app, "Jump to the bottom");
            let end = app.list_end.expect("the list ends").0;
            assert!(at(&app) > 300.0 && (at(&app) - end).abs() < 1.0, "{}", at(&app));
            let (_, disabled, top) = find(&tree, "Jump to the top").expect("below the last song");
            assert!(!disabled);
            let top = top.expect("placed");
            let player = egui::PanelState::load(&ctx, egui::Id::new("player-bar"))
                .unwrap()
                .outer_rect;
            assert!(top.y1 <= f64::from(player.top()), "in view");
            let sidebar = egui::PanelState::load(&ctx, egui::Id::new("sidebar"))
                .unwrap()
                .outer_rect;
            let middle = (f64::from(sidebar.right()) + 1280.0) / 2.0;
            assert!(((top.x0 + top.x1) / 2.0 - middle).abs() < 8.0, "centred");
            // The last song is right above it.
            let last_row = tree
                .nodes
                .iter()
                .filter(|(_, node)| node.role() == Role::Button)
                .filter_map(|(_, node)| node.bounds())
                .filter(|at| {
                    at.x0 > f64::from(sidebar.right())
                        && at.y1 <= top.y0
                        && at.x1 - at.x0 > 300.0
                })
                .map(|at| at.y1)
                .fold(0.0, f64::max);
            assert!(top.y0 - last_row < 60.0, "{last_row} then {top:?}");
            press(&mut app, "Jump to the top");
            assert_eq!(at(&app), 0.0);
            // Offline, it still goes.
            app.network_reachable = false;
            press(&mut app, "Jump to the bottom");
            assert!(at(&app) > 300.0, "offline");
            app.network_reachable = true;
            app.open(Page::Home);
            let tree = frames(&mut app);
            for label in ["Jump to the bottom", "Jump to the top"] {
                assert!(find(&tree, label).is_none(), "Home is no list");
            }
            app.backend.shutdown();
        }
        let (ctx, mut app) = accessible_app("jump-buttons-short");
        app.open(Page::Playlist("pl1".into()));
        let page = app.playlist_pages.get_mut("pl1").unwrap();
        page.items.items.truncate(3);
        page.items.total = Some(3);
        page.items.revision += 1;
        for _ in 0..4 {
            accessible_frame(&ctx, &mut app, vec![]);
        }
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        for label in ["Jump to the bottom", "Jump to the top"] {
            assert!(
                !tree
                    .nodes
                    .iter()
                    .any(|(_, node)| node.label() == Some(label)),
                "it all fits"
            );
        }
        app.backend.shutdown();
    }

    /// The lyrics panel goes as narrow as a column of words and as wide as
    /// the page beside it allows.
    #[test]
    fn the_lyrics_panel_can_be_thin_or_wide() {
        use egui::accesskit::Role;
        for (chosen, drawn) in [(60.0, 140.0), (140.0, 140.0), (900.0, 900.0), (3000.0, 1560.0)] {
            let (ctx, mut app) = accessible_app(&format!("lyrics-width-{chosen}"));
            app.settings.sidebar_visible = false;
            app.show_lyrics_panel = true;
            app.settings.lyrics_width = chosen;
            app.lyrics_following = false;
            for _ in 0..3 {
                view_frame_sized(&ctx, &mut app, vec![], App::frame_ui, egui::vec2(1920.0, 800.0));
            }
            let panel = egui::PanelState::load(&ctx, egui::Id::new("lyrics-panel"))
                .unwrap()
                .outer_rect;
            assert!((panel.width() - drawn).abs() < 1.5, "{chosen}: {panel:?}");
            // Scrolled by hand, so its widest set of buttons shows.
            app.lyrics = crate::model::Loadable::Loaded(Some(crate::lyrics::Lyrics {
                lines: vec![crate::lyrics::Line {
                    at_ms: Some(0),
                    text: "Words".into(),
                    words: Vec::new(),
                }],
                synced: true,
                ..Default::default()
            }));
            app.lyrics_following = false;
            let (tree, _) = sidebar_frame(&ctx, &mut app, egui::vec2(1920.0, 800.0), vec![]);
            let mut drawn_at = Vec::new();
            for button in ["Full screen lyrics", "Pop out the lyrics", "Follow"] {
                let id = accessible_node(&tree, button, Role::Button);
                let node = tree.nodes.iter().find(|(node, _)| *node == id).unwrap();
                let at = node.1.bounds().unwrap();
                assert!(
                    at.x0 >= f64::from(panel.left()) && at.x1 <= f64::from(panel.right()),
                    "{button} at {chosen}: {at:?} in {panel:?}"
                );
                drawn_at.push(at);
            }
            // The pop-out button sits just before full screen, on its row.
            let (full, out) = (drawn_at[0], drawn_at[1]);
            assert!(
                out.x1 <= full.x0 && (out.y0 - full.y0).abs() < 1.0,
                "at {chosen}: {out:?} beside {full:?}"
            );
            app.backend.shutdown();
        }
    }

    /// The lyrics' own window shows them with the way back to the panel,
    /// and the panel stays closed meanwhile.
    #[test]
    fn the_lyrics_window_offers_the_way_back() {
        use egui::accesskit::Role;
        let (ctx, mut app) = accessible_app("lyrics-popout");
        app.settings.sidebar_visible = false;
        app.show_lyrics_panel = false;
        app.lyrics_popout = true;
        let (tree, _) = sidebar_frame(&ctx, &mut app, egui::vec2(1280.0, 800.0), vec![]);
        accessible_node(&tree, "Put the lyrics back in the side panel", Role::Button);
        assert!(egui::PanelState::load(&ctx, egui::Id::new("lyrics-panel")).is_none());
        app.backend.shutdown();
    }

    /// The zoom keys size the lyrics' words while the panel is selected, by a
    /// press in it, and the whole interface as before otherwise.
    #[test]
    fn the_zoom_keys_size_the_lyrics_while_they_are_selected() {
        let (ctx, mut app) = accessible_app("lyrics-zoom-keys");
        app.show_lyrics_panel = true;
        let zoom = |key: egui::Key| keyboard(key, egui::Modifiers::COMMAND);
        let press = |at: egui::Pos2, button: egui::PointerButton| {
            let press = |pressed| egui::Event::PointerButton {
                pos: at,
                button,
                pressed,
                modifiers: egui::Modifiers::NONE,
            };
            [
                vec![egui::Event::PointerMoved(at), press(true)],
                vec![press(false)],
            ]
        };
        accessible_frame(&ctx, &mut app, vec![]);
        accessible_frame(&ctx, &mut app, vec![]);
        let panel = egui::PanelState::load(&ctx, egui::Id::new("lyrics-panel"))
            .unwrap()
            .outer_rect;
        let heading = panel.left_top() + egui::vec2(90.0, 26.0);
        let page = egui::pos2(700.0, 420.0);

        // Not selected: the interface.
        accessible_frame(&ctx, &mut app, vec![zoom(egui::Key::Plus)]);
        accessible_frame(&ctx, &mut app, vec![]);
        assert!(ctx.zoom_factor() > 1.05, "as before");
        assert_eq!(app.settings.lyrics_scale, 1.0);
        accessible_frame(&ctx, &mut app, vec![zoom(egui::Key::Num0)]);
        for _ in 0..3 {
            accessible_frame(&ctx, &mut app, vec![]);
        }
        assert_eq!(ctx.zoom_factor(), 1.0);

        // Pressed: the words alone, by any of the three keys.
        for frame in press(heading, egui::PointerButton::Primary) {
            accessible_frame(&ctx, &mut app, frame);
        }
        assert!(app.lyrics_selected);
        for (key, scale) in [
            (egui::Key::Plus, 1.1),
            (egui::Key::Equals, 1.2),
            (egui::Key::Minus, 1.1),
            (egui::Key::Num0, 1.0),
            (egui::Key::Minus, 0.9),
        ] {
            accessible_frame(&ctx, &mut app, vec![zoom(key)]);
            accessible_frame(&ctx, &mut app, vec![]);
            assert!(
                (app.settings.lyrics_scale - scale).abs() < 0.001,
                "{key:?}: {}",
                app.settings.lyrics_scale
            );
            assert_eq!(ctx.zoom_factor(), 1.0, "{key:?}: the interface stays");
        }

        // Pressed elsewhere: the interface again.
        for frame in press(page, egui::PointerButton::Secondary) {
            accessible_frame(&ctx, &mut app, frame);
        }
        assert!(!app.lyrics_selected);
        accessible_frame(&ctx, &mut app, vec![zoom(egui::Key::Plus)]);
        accessible_frame(&ctx, &mut app, vec![]);
        assert!(ctx.zoom_factor() > 1.05);
        assert!((app.settings.lyrics_scale - 0.9).abs() < 0.001);
        ctx.set_zoom_factor(1.0);
        accessible_frame(&ctx, &mut app, vec![]);
        accessible_frame(&ctx, &mut app, vec![]);

        // Typing takes them from the lyrics, and so does closing the panel.
        app.lyrics_selected = true;
        app.apply(Action::FocusSearch, &ctx);
        accessible_frame(&ctx, &mut app, vec![]);
        accessible_frame(&ctx, &mut app, vec![]);
        assert!(!app.lyrics_selected, "the search box has the keyboard");
        app.lyrics_selected = true;
        app.show_lyrics_panel = false;
        accessible_frame(&ctx, &mut app, vec![]);
        assert!(!app.lyrics_selected);
        app.backend.shutdown();
    }

    /// Ctrl and the wheel over the lyrics panel make the words larger, kept
    /// with the settings and within their bounds.
    #[test]
    fn ctrl_and_the_wheel_size_the_lyrics() {
        let (ctx, mut app) = accessible_app("lyrics-zoom");
        app.show_lyrics_panel = true;
        accessible_frame(&ctx, &mut app, vec![]);
        accessible_frame(&ctx, &mut app, vec![]);
        let at = egui::pos2(1200.0, 420.0);
        let wheel = |up: f32| {
            vec![
                egui::Event::PointerMoved(at),
                egui::Event::MouseWheel {
                    unit: egui::MouseWheelUnit::Line,
                    delta: egui::vec2(0.0, up),
                    modifiers: egui::Modifiers::CTRL,
                    phase: egui::TouchPhase::Move,
                },
            ]
        };
        accessible_frame(&ctx, &mut app, wheel(3.0));
        for _ in 0..30 {
            accessible_frame(&ctx, &mut app, vec![]);
        }
        assert!(
            app.settings.lyrics_scale > 1.05,
            "larger: {}",
            app.settings.lyrics_scale
        );
        for _ in 0..40 {
            accessible_frame(&ctx, &mut app, wheel(-20.0));
        }
        assert_eq!(
            app.settings.lyrics_scale,
            *crate::settings::LYRICS_SCALE.start()
        );
        let older: Settings = serde_json::from_str("{}").unwrap();
        assert_eq!(older.lyrics_scale, 1.0);
        app.backend.shutdown();
    }

    /// The Library's pane and the middle each show a playlist, or the same
    /// one twice, at any width, with no two widgets sharing an id; the list
    /// keys are for the one last clicked.
    #[test]
    fn two_playlists_stand_side_by_side() {
        use egui::accesskit::{Action as Do, Role};
        let (ctx, mut app) = accessible_app("library-pane-playlist");
        app.settings.sidebar_visible = true;
        app.show_queue_panel = false;
        app.open(Page::Playlist("pl1".into()));
        let one = Page::Playlist("pl1".into());
        for held in ["pl1", "pl2"] {
            app.actions
                .push(Action::OpenInLibraryPane(Page::Playlist(held.into())));
            for width in [760.0, 1080.0, 1600.0] {
                for _ in 0..3 {
                    let seen = vacuum_frame_sized(&ctx, &mut app, egui::vec2(width, 800.0));
                    let clash = seen
                        .iter()
                        .find(|text| text.contains(" use of ") && text.contains(" ID "));
                    assert_eq!(clash, None, "{held} at {width}");
                }
            }
        }
        for page in [
            Page::LikedSongs,
            Page::LocalFiles,
            Page::Albums,
            Page::TopSongs,
            Page::NewReleases,
            Page::Artist("art0".into()),
        ] {
            app.open(page.clone());
            app.actions.push(Action::OpenInLibraryPane(page.clone()));
            for _ in 0..3 {
                let seen = vacuum_frame_sized(&ctx, &mut app, egui::vec2(1080.0, 800.0));
                let clash = seen
                    .iter()
                    .find(|text| text.contains(" use of ") && text.contains(" ID "));
                assert_eq!(clash, None, "{page:?}");
            }
        }
        let two = Page::LikedSongs;
        app.open(one.clone());
        app.actions.push(Action::OpenInLibraryPane(two.clone()));
        for _ in 0..3 {
            accessible_frame(&ctx, &mut app, vec![]);
        }
        let pane = egui::containers::panel::PanelState::load(
            &ctx,
            egui::Id::new(crate::ui::sidebar::PAGE_PANEL),
        )
        .expect("the pane was drawn")
        .outer_rect;
        assert!(
            pane.width() >= crate::ui::SIDEBAR_PAGE_MIN_WIDTH,
            "{pane:?}"
        );
        let select_all = egui::Event::Key {
            key: egui::Key::A,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::COMMAND,
        };
        // Beside the headings, where a click does nothing else.
        for (x, picked, other) in [(pane.right() - 30.0, &two, &one), (1250.0, &one, &two)] {
            let at = egui::pos2(x, pane.top() + 60.0);
            for pressed in [true, false] {
                accessible_frame(
                    &ctx,
                    &mut app,
                    vec![
                        egui::Event::PointerMoved(at),
                        egui::Event::PointerButton {
                            pos: at,
                            button: egui::PointerButton::Primary,
                            pressed,
                            modifiers: egui::Modifiers::NONE,
                        },
                    ],
                );
            }
            accessible_frame(&ctx, &mut app, vec![select_all.clone()]);
            accessible_frame(&ctx, &mut app, vec![]);
            assert!(app.picked_rows(picked).is_some(), "{picked:?}");
            assert!(app.picked_rows(other).is_none(), "{other:?}");
        }
        assert_eq!(app.page(), &one);
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        let back = accessible_node(&tree, "Back to the Library", Role::Button);
        accessible_frame(
            &ctx,
            &mut app,
            vec![accessible_action(back, Do::Click, None)],
        );
        assert_eq!(app.library_pane_page(), None);
        app.backend.shutdown();
    }

    /// Both panes show the Library at once, each with its own views, and
    /// no two widgets share an id; a view chosen in pane 1 is pane 1's.
    #[test]
    fn both_panes_show_the_library_with_their_own_views() {
        use egui::accesskit::{Action as Do, Role};
        let (ctx, mut app) = accessible_app("library-in-both-panes");
        app.settings.sidebar_visible = true;
        app.show_queue_panel = false;
        app.open(Page::Library);
        for _ in 0..3 {
            let seen = vacuum_frame_sized(&ctx, &mut app, egui::vec2(1280.0, 800.0));
            let clash = seen
                .iter()
                .find(|text| text.contains(" use of ") && text.contains(" ID "));
            assert_eq!(clash, None);
        }
        assert!(app.library_in_middle());
        assert_eq!(app.library_pane_page(), None);
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        let views = |tree: &egui::accesskit::TreeUpdate| {
            let mut found: Vec<_> = tree
                .nodes
                .iter()
                .filter(|(_, node)| {
                    node.role() == Role::RadioButton && node.label() == Some("Show as grid")
                })
                .map(|(id, node)| (*id, node.bounds().map(|b| b.x0).unwrap_or_default()))
                .collect();
            found.sort_by(|a, b| a.1.total_cmp(&b.1));
            found
        };
        let grids = views(&tree);
        assert_eq!(grids.len(), 2, "a Show as in each pane");

        // A view chosen in one pane leaves the other's alone. Pane 1 looks
        // as pane 2 does until it has a look of its own.
        let buttons = |tree: &egui::accesskit::TreeUpdate, label: &str| {
            let mut found: Vec<_> = tree
                .nodes
                .iter()
                .filter(|(_, node)| node.role() == Role::RadioButton && node.label() == Some(label))
                .map(|(id, node)| (*id, node.bounds().map(|b| b.x0).unwrap_or_default()))
                .collect();
            found.sort_by(|a, b| a.1.total_cmp(&b.1));
            found.into_iter().map(|(id, _)| id).collect::<Vec<_>>()
        };
        let first = buttons(&tree, "Show as grid")[0];
        accessible_frame(&ctx, &mut app, vec![accessible_action(first, Do::Click, None)]);
        accessible_frame(&ctx, &mut app, vec![]);
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        if app.settings.sidebar_grid {
            // That was pane 2's; pane 1 follows it until told otherwise.
            assert_eq!(app.settings.middle_library, None);
            let list = buttons(&tree, "Show as list")[1];
            accessible_frame(&ctx, &mut app, vec![accessible_action(list, Do::Click, None)]);
            accessible_frame(&ctx, &mut app, vec![]);
            assert!(app.settings.sidebar_grid, "pane 2 keeps its cards");
            assert!(app.settings.middle_library.is_some_and(|look| !look.grid && !look.map));
        } else {
            // That was pane 1's.
            assert!(app.settings.middle_library.is_some_and(|look| look.grid));
            let grid = buttons(&tree, "Show as grid")[1];
            accessible_frame(&ctx, &mut app, vec![accessible_action(grid, Do::Click, None)]);
            accessible_frame(&ctx, &mut app, vec![]);
            assert!(app.settings.sidebar_grid, "pane 2 shows cards");
            assert!(app.settings.middle_library.is_some_and(|look| look.grid));
        }
        app.backend.shutdown();
    }

    /// Either pane holds any page but the Library, with no two widgets
    /// sharing an id, under the same row: the Library, back, forward,
    /// Refresh and the two changing places. Pane 1 has it beside the
    /// Library too.
    #[test]
    fn the_two_panes_are_equals() {
        use egui::accesskit::{Action as Do, Role};
        let (ctx, mut app) = accessible_app("two-equal-panes");
        app.settings.sidebar_visible = true;
        app.show_queue_panel = false;
        let one = Page::Playlist("pl1".into());
        for page in [
            Page::Home,
            Page::Search,
            Page::Settings,
            Page::Queue,
            Page::Game,
        ] {
            app.open(one.clone());
            app.actions.push(Action::OpenInLibraryPane(page.clone()));
            for _ in 0..3 {
                let seen = vacuum_frame_sized(&ctx, &mut app, egui::vec2(1280.0, 800.0));
                let clash = seen
                    .iter()
                    .find(|text| text.contains(" use of ") && text.contains(" ID "));
                assert_eq!(clash, None, "{page:?}");
            }
            assert_eq!(app.library_pane_page(), Some(&page), "{page:?}");
            assert_eq!(app.page(), &one, "{page:?}");
        }
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        let count = |tree: &egui::accesskit::TreeUpdate, label: &str| {
            tree.nodes
                .iter()
                .filter(|(_, node)| node.role() == Role::Button && node.label() == Some(label))
                .count()
        };
        for label in ["Back", "Forward"] {
            assert!(count(&tree, label) >= 2, "{label} over both panes");
        }
        assert_eq!(count(&tree, "Swap the panes"), 2);
        assert_eq!(count(&tree, "Back to the Library"), 1, "pane 2's");
        assert_eq!(count(&tree, "Show the Library here"), 1, "pane 1's");

        // Pane 1's Library button brings the Library there and leaves pane
        // 2 its page.
        let here = accessible_node(&tree, "Show the Library here", Role::Button);
        accessible_frame(&ctx, &mut app, vec![accessible_action(here, Do::Click, None)]);
        assert_eq!(app.page(), &Page::Library);
        assert_eq!(app.library_pane_page(), Some(&Page::Game));

        // Beside the Library in pane 2, pane 1 keeps its own row (round
        // 161: "Pane 1 has no top bar controls which is a painn").
        app.apply(Action::SwapLibraryPage, &ctx);
        assert_eq!(app.page(), &Page::Game);
        assert_eq!(app.library_pane_page(), None);
        accessible_frame(&ctx, &mut app, vec![]);
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        assert_eq!(count(&tree, "Show the Library here"), 1);
        assert_eq!(count(&tree, "Swap the panes"), 1, "pane 1's");
        assert_eq!(count(&tree, "Refresh (F5)"), 0, "the game is not read");

        // With pane 2 hidden, the row stays, and a page read from Spotify
        // has Refresh in it, which reads that page again.
        app.open(one.clone());
        app.settings.sidebar_visible = false;
        accessible_frame(&ctx, &mut app, vec![]);
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        assert_eq!(count(&tree, "Show the Library here"), 1);
        assert_eq!(count(&tree, "Swap the panes"), 0, "no pane 2 to swap with");
        assert_eq!(
            count(&tree, "Refresh (F5)") + count(&tree, "Refreshing…"),
            1,
            "Refresh, or its wait while the playlist loads"
        );

        // The Library in the middle has its own header and no row.
        app.settings.sidebar_visible = true;
        app.open(Page::Library);
        accessible_frame(&ctx, &mut app, vec![]);
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        assert_eq!(count(&tree, "Show the Library here"), 0);
        app.backend.shutdown();
    }

    /// Home's map in the middle opens what is clicked in the Library's pane
    /// while that holds a page, and in its own place while it does not.
    #[cfg(feature = "demo")]
    #[test]
    fn the_map_in_the_middle_opens_in_the_library_pane() {
        use egui::accesskit::{Action as Do, Role};
        for held in [true, false] {
            let (ctx, mut app) = accessible_app(&format!("map-beside-a-page-{held}"));
            app.settings.sidebar_visible = held;
            app.settings.library_opens_beside = true;
            apply_flags(&mut app, None, Some("playlist-map"));
            if held {
                app.actions
                    .push(Action::OpenInLibraryPane(Page::Playlist("pl2".into())));
            }
            let tree = settled_map(&ctx, &mut app, vec![]);
            let node = tree
                .nodes
                .iter()
                .find(|(_, node)| {
                    node.role() == Role::Button
                        && node
                            .label()
                            .is_some_and(|label| label.starts_with("Late night focus"))
                })
                .expect("the playlist is on the map")
                .0;
            for _ in 0..3 {
                accessible_frame(
                    &ctx,
                    &mut app,
                    vec![accessible_action(node, Do::Click, None)],
                );
            }
            let late = Page::Playlist("pl1".into());
            if held {
                assert_eq!(app.library_pane_page(), Some(&late));
                assert_eq!(app.page(), &Page::Home, "the map stays");
            } else {
                assert_eq!(app.page(), &late);
            }
            app.backend.shutdown();
        }
    }

    /// Look & feel shows Side panels side by side, on by default, and
    /// turning it off is kept.
    #[test]
    fn side_panels_side_by_side_is_in_look_and_feel() {
        use egui::accesskit::{Action as Do, Role, Toggled};
        let (ctx, mut app) = accessible_app("stack-side-panels-setting");
        app.settings_category = crate::model::SettingsCategory::Look;
        app.open(Page::Settings);
        accessible_frame(&ctx, &mut app, vec![]);
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        let id = accessible_node(&tree, "Side panels side by side", Role::CheckBox);
        let node = &tree
            .nodes
            .iter()
            .find(|(node_id, _)| *node_id == id)
            .unwrap()
            .1;
        assert_eq!(node.toggled(), Some(Toggled::True));
        accessible_frame(&ctx, &mut app, vec![accessible_action(id, Do::Click, None)]);
        assert!(!app.settings.stack_side_panels);
        app.backend.shutdown();
    }

    #[test]
    fn wayland_on_top_setting_is_disabled_and_does_not_look_active() {
        use egui::accesskit::{Role, Toggled};
        let (ctx, mut app) = accessible_app("wayland-on-top");
        // The Settings category with the rows this looks at.
        app.settings_category = crate::model::SettingsCategory::Look;
        app.window_level_supported = false;
        app.settings.winamp_on_top = true;
        app.open(Page::Settings);
        accessible_frame(&ctx, &mut app, vec![]);
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        let id = accessible_node(&tree, "Always on top", Role::CheckBox);
        let node = &tree
            .nodes
            .iter()
            .find(|(node_id, _)| *node_id == id)
            .unwrap()
            .1;
        assert!(node.is_disabled());
        assert_eq!(node.toggled(), Some(Toggled::False));
        assert!(
            app.settings.winamp_on_top,
            "the saved preference is preserved"
        );
        app.backend.shutdown();
    }

    fn frame(ctx: &egui::Context, app: &mut App) {
        frame_events(ctx, app, Vec::new());
    }

    /// Where a line of lyrics was drawn, in a frame of full screen lyrics.
    #[cfg(feature = "milkdrop")]
    fn lyric_at(ctx: &egui::Context, app: &mut App, line: &str) -> egui::Pos2 {
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(1280.0, 800.0),
            )),
            ..Default::default()
        };
        let mut output = ctx.run_ui(input, |ui| app.frame_ui(ui));
        output.textures_delta.clear();
        output
            .shapes
            .iter()
            .find_map(|shape| match &shape.shape {
                egui::Shape::Text(text) if text.galley.job.text == line => {
                    Some(text.pos + text.galley.size() / 2.0)
                }
                _ => None,
            })
            .expect("the line is drawn")
    }

    /// A frame at this input time, with what egui hands back.
    #[cfg(feature = "milkdrop")]
    fn timed(
        ctx: &egui::Context,
        app: &mut App,
        time: f64,
        events: Vec<egui::Event>,
    ) -> Vec<String> {
        let (text, _) = timed_output(ctx, app, time, events);
        text
    }

    #[cfg(feature = "milkdrop")]
    fn timed_output(
        ctx: &egui::Context,
        app: &mut App,
        time: f64,
        events: Vec<egui::Event>,
    ) -> (Vec<String>, egui::CursorIcon) {
        let input = egui::RawInput {
            time: Some(time),
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(1280.0, 800.0),
            )),
            events,
            ..Default::default()
        };
        let mut output = ctx.run_ui(input, |ui| app.frame_ui(ui));
        output.textures_delta.clear();
        let text = output
            .shapes
            .iter()
            .filter_map(|shape| match &shape.shape {
                egui::Shape::Text(text) => Some(text.galley.job.text.clone()),
                _ => None,
            })
            .collect();
        (text, output.platform_output.cursor_icon)
    }

    #[cfg(feature = "milkdrop")]
    fn immersive_app(name: &str) -> (egui::Context, App) {
        use crate::milkdrop::pane::Picture;
        let (ctx, mut app) = accessible_app(name);
        app.backend.set_offline(true);
        populate(&mut app);
        app.show_lyrics_panel = true;
        app.lyrics_fullscreen = Some(false);
        app.lyrics = Loadable::Loaded(Some(sample_lyrics()));
        app.lyrics_following = false;
        app.answer_milkdrop(Picture::Frame(egui::TextureId::default()));
        // With a preset here, nothing is fetched.
        let presets = app.dirs.milkdrop_dir();
        std::fs::create_dir_all(&presets).unwrap();
        std::fs::write(presets.join("test.milk"), "").unwrap();
        (ctx, app)
    }

    /// The cover opens MilkDrop alone; any click brings back just what was
    /// there; the controls come with the mouse and go again.
    #[cfg(feature = "milkdrop")]
    #[test]
    fn the_cover_opens_milkdrop_alone_and_any_click_comes_back() {
        use egui::PointerButton::Primary;
        const LINE: &str = "Streetlights blinking down the river road";
        const BAR: &str = "1:23";
        let (ctx, mut app) = immersive_app("immersive");
        let cover = egui::pos2(288.0, 300.0);
        let mut t = 10.0;
        let mut step = |ctx: &egui::Context, app: &mut App, events| {
            t += 0.1;
            timed_output(ctx, app, t, events)
        };
        let (text, _) = step(&ctx, &mut app, vec![egui::Event::PointerMoved(cover)]);
        assert!(text.iter().any(|text| text == LINE), "lyrics to begin with");
        step(&ctx, &mut app, Vec::new());
        step(&ctx, &mut app, pointer_click(cover, Primary));
        assert!(
            !app.settings.lyrics_milkdrop,
            "the backdrop's memory is safe"
        );
        assert!(app.milkdrop_behind_lyrics(), "MilkDrop comes on");
        step(&ctx, &mut app, Vec::new());
        let (text, cursor) = step(&ctx, &mut app, Vec::new());
        assert!(app.immersive());
        assert!(text.is_empty(), "nothing but the picture: {text:?}");
        assert_eq!(cursor, egui::CursorIcon::None, "and no cursor while idle");

        // The mouse brings the controls over the picture, and they leave.
        let (text, cursor) = step(
            &ctx,
            &mut app,
            vec![egui::Event::PointerMoved(cover + egui::vec2(9.0, 0.0))],
        );
        assert!(text.iter().any(|text| text.contains(BAR)), "{text:?}");
        assert_ne!(cursor, egui::CursorIcon::None);
        let (text, _) = timed_output(&ctx, &mut app, 40.0, Vec::new());
        assert!(text.is_empty(), "gone again: {text:?}");

        // Any click: lyrics again, and the backdrop off as it was.
        let far = egui::pos2(1000.0, 100.0);
        timed(&ctx, &mut app, 41.0, vec![egui::Event::PointerMoved(far)]);
        timed(&ctx, &mut app, 41.1, pointer_click(far, Primary));
        assert!(!app.immersive());
        assert!(!app.milkdrop_behind_lyrics(), "off as it was, not toggled");
        let text = timed(&ctx, &mut app, 41.2, Vec::new());
        assert!(text.iter().any(|text| text == LINE));

        // With the backdrop on, it stays on.
        app.actions.push(Action::ToggleLyricsMilkdrop);
        timed(&ctx, &mut app, 45.0, vec![egui::Event::PointerMoved(cover)]);
        timed(&ctx, &mut app, 45.1, Vec::new());
        timed(&ctx, &mut app, 45.2, pointer_click(cover, Primary));
        timed(&ctx, &mut app, 45.3, Vec::new());
        timed(&ctx, &mut app, 45.4, Vec::new());
        assert!(app.immersive());
        timed(&ctx, &mut app, 45.5, pointer_click(far, Primary));
        assert!(app.milkdrop_behind_lyrics(), "on as it was");
        assert!(app.settings.lyrics_milkdrop);
        app.actions.push(Action::ToggleLyricsMilkdrop);
        timed(&ctx, &mut app, 45.6, Vec::new());

        // Esc leaves full screen as ever, and the backdrop as it was.
        timed(&ctx, &mut app, 49.8, vec![egui::Event::PointerMoved(cover)]);
        timed(&ctx, &mut app, 49.9, Vec::new());
        timed(&ctx, &mut app, 50.0, pointer_click(cover, Primary));
        timed(&ctx, &mut app, 50.1, Vec::new());
        timed(&ctx, &mut app, 50.2, Vec::new());
        assert!(app.immersive());
        let esc = egui::Event::Key {
            key: egui::Key::Escape,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        };
        timed(&ctx, &mut app, 50.3, vec![esc]);
        assert!(app.lyrics_fullscreen.is_none());
        assert!(!app.immersive());
        app.actions.push(Action::SetLyricsFullscreen(true));
        timed(&ctx, &mut app, 50.4, Vec::new());
        assert!(!app.milkdrop_behind_lyrics());
        app.lyrics = Loadable::Loaded(Some(sample_lyrics()));

        // V stays a choice of its own: MilkDrop off, and remembered.
        timed(&ctx, &mut app, 54.8, vec![egui::Event::PointerMoved(cover)]);
        timed(&ctx, &mut app, 54.9, Vec::new());
        timed(&ctx, &mut app, 55.0, pointer_click(cover, Primary));
        timed(&ctx, &mut app, 55.1, Vec::new());
        timed(&ctx, &mut app, 55.2, Vec::new());
        assert!(app.immersive());
        let key = |key| egui::Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        };
        timed(&ctx, &mut app, 55.3, vec![key(egui::Key::N)]);
        assert!(app.immersive(), "N changes the preset and nothing else");
        timed(&ctx, &mut app, 55.4, vec![key(egui::Key::V)]);
        assert!(!app.immersive());
        assert!(!app.milkdrop_behind_lyrics(), "V is the backdrop's own key");
        app.backend.shutdown();
    }

    /// With no MilkDrop, or no art to click, nothing changes.
    #[cfg(feature = "milkdrop")]
    #[test]
    fn the_cover_changes_nothing_without_milkdrop_or_art() {
        use crate::milkdrop::pane::Picture;
        use egui::PointerButton::Primary;
        let (ctx, mut app) = immersive_app("immersive-none");
        app.answer_milkdrop(Picture::None);
        let cover = egui::pos2(288.0, 300.0);
        timed(&ctx, &mut app, 10.0, vec![egui::Event::PointerMoved(cover)]);
        timed(&ctx, &mut app, 10.1, Vec::new());
        timed(&ctx, &mut app, 10.2, pointer_click(cover, Primary));
        for frame in 0..4 {
            timed(&ctx, &mut app, 10.3 + f64::from(frame) / 10.0, Vec::new());
        }
        assert!(!app.immersive());
        assert!(!app.milkdrop_behind_lyrics(), "and the backdrop as it was");

        let (ctx, mut app) = immersive_app("immersive-no-art");
        if let Some(remote) = &mut app.remote
            && let Some(PlayableItem::Track(track)) = &mut remote.state.item
        {
            track.album = None;
        }
        timed(&ctx, &mut app, 10.0, vec![egui::Event::PointerMoved(cover)]);
        timed(&ctx, &mut app, 10.1, Vec::new());
        timed(&ctx, &mut app, 10.2, pointer_click(cover, Primary));
        timed(&ctx, &mut app, 10.3, Vec::new());
        timed(&ctx, &mut app, 10.4, Vec::new());
        assert!(!app.immersive());
        app.backend.shutdown();
    }

    /// A click on nothing in full screen lyrics is the backdrop's switch, and
    /// nothing else that happens there touches it.
    #[cfg(feature = "milkdrop")]
    #[test]
    fn only_a_click_on_nothing_switches_the_lyrics_backdrop() {
        use egui::PointerButton::Primary;
        let (ctx, mut app) = accessible_app("lyrics-backdrop-click");
        app.backend.set_offline(true);
        populate(&mut app);
        app.show_lyrics_panel = true;
        app.lyrics_fullscreen = Some(false);
        app.lyrics = Loadable::Loaded(Some(sample_lyrics()));
        app.lyrics_following = false;
        let empty = egui::pos2(20.0, 400.0);
        for _ in 0..3 {
            frame(&ctx, &mut app);
        }
        assert!(!app.milkdrop_behind_lyrics(), "the art by default");

        // Far enough apart in time that no two make a double click.
        let run = |ctx: &egui::Context, app: &mut App, events: Vec<egui::Event>| {
            let time = ctx.input(|input| input.time) + 2.0;
            let input = egui::RawInput {
                time: Some(time),
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(1280.0, 800.0),
                )),
                events,
                ..Default::default()
            };
            let mut output = ctx.run_ui(input, |ui| app.frame_ui(ui));
            output.textures_delta.clear();
        };
        run(&ctx, &mut app, vec![egui::Event::PointerMoved(empty)]);
        run(&ctx, &mut app, pointer_click(empty, Primary));
        assert!(app.milkdrop_behind_lyrics(), "a click turns it on");
        assert!(app.settings.lyrics_milkdrop, "remembered as V is");
        run(&ctx, &mut app, Vec::new());
        run(&ctx, &mut app, pointer_click(empty, Primary));
        assert!(!app.milkdrop_behind_lyrics(), "and off");
        run(&ctx, &mut app, Vec::new());

        // A drag is no click.
        let press = |pos, pressed| egui::Event::PointerButton {
            pos,
            button: Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        let far = egui::pos2(160.0, 400.0);
        run(&ctx, &mut app, vec![press(empty, true)]);
        run(&ctx, &mut app, vec![egui::Event::PointerMoved(far)]);
        run(&ctx, &mut app, vec![press(far, false)]);
        assert!(!app.milkdrop_behind_lyrics(), "dragged, not clicked");

        // A synced line still seeks and a plain one does nothing; neither
        // reaches the backdrop.
        let line = lyric_at(&ctx, &mut app, "Streetlights blinking down the river road");
        run(&ctx, &mut app, vec![egui::Event::PointerMoved(line)]);
        run(&ctx, &mut app, pointer_click(line, Primary));
        assert!(!app.milkdrop_behind_lyrics(), "a timed line");
        if let Loadable::Loaded(Some(lyrics)) = &mut app.lyrics {
            lyrics.synced = false;
        }
        app.lyrics_following = false;
        run(&ctx, &mut app, Vec::new());
        let line = lyric_at(&ctx, &mut app, "Streetlights blinking down the river road");
        run(&ctx, &mut app, vec![egui::Event::PointerMoved(line)]);
        run(&ctx, &mut app, pointer_click(line, Primary));
        assert!(!app.milkdrop_behind_lyrics(), "an untimed line");

        // A double click is two clicks, back where it started, and leaves
        // nothing: full screen has no double click of its own.
        run(&ctx, &mut app, vec![egui::Event::PointerMoved(empty)]);
        frame_clicks_close_together(&ctx, &mut app, empty);
        assert!(app.lyrics_fullscreen.is_some());
        assert!(!app.milkdrop_behind_lyrics(), "off, on, off");

        // The bar's button is a control: it leaves and comes back, and the
        // backdrop stays out of it.
        let button = egui::pos2(1280.0 - 16.0 - 15.0, 800.0 - 45.0);
        run(&ctx, &mut app, vec![egui::Event::PointerMoved(button)]);
        run(&ctx, &mut app, pointer_click(button, Primary));
        assert!(app.lyrics_fullscreen.is_none(), "the button leaves");
        assert!(!app.settings.lyrics_milkdrop);
        run(&ctx, &mut app, Vec::new());
        run(&ctx, &mut app, Vec::new());
        run(&ctx, &mut app, pointer_click(button, Primary));
        assert!(app.lyrics_fullscreen.is_some(), "and enters");
        assert!(!app.settings.lyrics_milkdrop);
    }

    #[cfg(feature = "milkdrop")]
    fn frame_clicks_close_together(ctx: &egui::Context, app: &mut App, at: egui::Pos2) {
        let start = ctx.input(|input| input.time) + 2.0;
        for step in 0..4 {
            let input = egui::RawInput {
                time: Some(start + f64::from(step) * 0.1),
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(1280.0, 800.0),
                )),
                events: if step % 2 == 0 {
                    pointer_click(at, egui::PointerButton::Primary)
                } else {
                    Vec::new()
                },
                ..Default::default()
            };
            let mut output = ctx.run_ui(input, |ui| app.frame_ui(ui));
            output.textures_delta.clear();
        }
    }

    #[test]
    fn an_idle_sonos_in_the_picker_transfers_instead_of_authorizing() {
        for palette in [
            crate::theme::Palette::dark(),
            crate::theme::Palette::light(),
        ] {
            let (ctx, mut app) = accessible_app("sonos-device-picker");
            app.backend.set_offline(true);
            app.palette = palette;
            app.local_ready = true;
            sonos_devices(&mut app, false);
            app.devices.clear();
            let draw = |app: &mut App, events: Vec<egui::Event>| {
                let mut output = ctx.run_ui(
                    egui::RawInput {
                        screen_rect: Some(egui::Rect::from_min_size(
                            egui::Pos2::ZERO,
                            egui::vec2(760.0, 620.0),
                        )),
                        events,
                        ..Default::default()
                    },
                    |_| crate::ui::devices::popup(app, &ctx),
                );
                output.textures_delta.clear();
                output
            };
            draw(&mut app, Vec::new());
            let output = draw(&mut app, Vec::new());
            let labels = menu_text(&output);
            assert_eq!(
                labels.iter().filter(|(text, _)| text == "Office").count(),
                1
            );
            let office = labels.iter().find(|(text, _)| text == "Office").unwrap().1;
            app.actions.clear();
            draw(
                &mut app,
                pointer_click(office.center(), egui::PointerButton::Primary),
            );
            assert!(app.actions.iter().any(
                |action| matches!(action, crate::model::Action::Transfer(id) if id == "office")
            ));
            assert!(
                !app.actions
                    .iter()
                    .any(|action| matches!(action, crate::model::Action::ActivateReceiver(_)))
            );
            app.backend.shutdown();
        }
    }

    #[test]
    fn a_long_device_list_stays_in_the_window_and_scrolls_to_the_last_speaker() {
        let (ctx, mut app) = accessible_app("long-device-list");
        app.backend.set_offline(true);
        app.show_devices = true;
        app.local_ready = true;
        app.receivers.clear();
        app.devices = (0..40)
            .map(|index| Device {
                id: Some(format!("speaker-{index}")),
                name: format!("Speaker {index:02}"),
                kind: "speaker".into(),
                ..Default::default()
            })
            .collect();
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(760.0, 620.0));
        ctx.data_mut(|data| {
            data.insert_temp(
                egui::Id::new(crate::ui::devices::BUTTON_RECT_ID),
                egui::Rect::from_min_size(egui::pos2(680.0, 580.0), egui::vec2(32.0, 32.0)),
            )
        });
        let draw = |app: &mut App, events: Vec<egui::Event>| {
            let mut output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(screen),
                    events,
                    ..Default::default()
                },
                |_| crate::ui::devices::popup(app, &ctx),
            );
            output.textures_delta.clear();
            output
        };
        // Open with only this computer, then let device discovery fill the list.
        let discovered = std::mem::take(&mut app.devices);
        draw(&mut app, vec![]);
        draw(&mut app, vec![]);
        app.devices = discovered;
        draw(&mut app, vec![]);
        let output = draw(&mut app, vec![]);
        let visible_speakers = output
            .shapes
            .iter()
            .filter(|shape| {
                matches!(&shape.shape, egui::epaint::Shape::Text(text)
                    if text.galley.job.text.starts_with("Speaker ")
                        && shape.clip_rect.contains_rect(text.visual_bounding_rect()))
            })
            .count();
        assert!(
            visible_speakers >= 5,
            "show several devices before scrolling, found {visible_speakers}"
        );
        let popup = egui::AreaState::load(&ctx, egui::Id::new("devices-popup"))
            .unwrap()
            .rect();
        assert!(screen.contains_rect(popup), "the popup must fit: {popup:?}");
        let cursor = popup.center();
        draw(
            &mut app,
            vec![
                egui::Event::PointerMoved(cursor),
                egui::Event::MouseWheel {
                    unit: egui::MouseWheelUnit::Point,
                    delta: egui::vec2(0.0, -10_000.0),
                    modifiers: egui::Modifiers::NONE,
                    phase: egui::TouchPhase::Move,
                },
            ],
        );
        let mut found = None;
        for _ in 0..30 {
            let output = draw(&mut app, vec![]);
            for shape in output.shapes {
                if let egui::epaint::Shape::Text(text) = shape.shape
                    && text.galley.job.text == "Speaker 39"
                    && shape.clip_rect.contains_rect(text.visual_bounding_rect())
                {
                    found = Some(text.visual_bounding_rect().center());
                }
            }
        }
        let last = found.expect("scrolling reaches the last speaker");
        app.actions.clear();
        draw(&mut app, pointer_click(last, egui::PointerButton::Primary));
        assert!(app.actions.iter().any(
            |action| matches!(action, crate::model::Action::Transfer(id) if id == "speaker-39")
        ));
        app.devices.clear();
        draw(&mut app, vec![]);
        draw(&mut app, vec![]);
        let popup = egui::AreaState::load(&ctx, egui::Id::new("devices-popup"))
            .unwrap()
            .rect();
        assert!(
            popup.height() < 160.0,
            "a list with only this computer should shrink to fit: {popup:?}"
        );
        app.backend.shutdown();
    }

    #[test]
    fn playlist_filter_preserves_edit_permissions_and_keyboard_selection() {
        use egui::accesskit::Role;
        for count in [1, 2] {
            let (ctx, mut app) = accessible_app(&format!("playlist-filter-{count}"));
            app.backend.set_offline(true);
            let owner = app.user_id().unwrap().to_string();
            let make = |id: &str, name: &str, owned: bool, collaborative| Playlist {
                id: id.into(),
                uri: format!("spotify:playlist:{id}"),
                name: name.into(),
                owner: crate::api::models::Owner {
                    id: Some(if owned {
                        owner.clone()
                    } else {
                        "another-user".into()
                    }),
                    ..Default::default()
                },
                collaborative,
                ..Default::default()
            };
            app.library.playlists = Loadable::Loaded(vec![
                make("readonly", "Night locked", false, false),
                make("owned", "Night drive", true, false),
                make("shared", "Night together", false, true),
                make("day", "Daylight", true, false),
            ]);
            let items: Vec<_> = (0..count).map(|i| PlayableItem::Track(track(i))).collect();
            let mut query = String::new();
            let draw = |app: &mut App, query: &mut String, focus: bool, events| {
                let mut output = ctx.run_ui(
                    egui::RawInput {
                        screen_rect: Some(egui::Rect::from_min_size(
                            egui::Pos2::ZERO,
                            egui::vec2(760.0, 620.0),
                        )),
                        events,
                        ..Default::default()
                    },
                    |ui| {
                        let field =
                            crate::ui::widgets::playlist_picker(ui, app, &items, query, None);
                        if focus {
                            field.request_focus();
                        }
                    },
                );
                output.textures_delta.clear();
                output
            };
            draw(&mut app, &mut query, true, vec![]);
            let output = draw(
                &mut app,
                &mut query,
                false,
                vec![egui::Event::Text("  NiGhT  ".into())],
            );
            assert_eq!(query, "  NiGhT  ");
            let tree = output.platform_output.accesskit_update.unwrap();
            for name in ["Night locked", "Daylight"] {
                assert!(
                    !tree
                        .nodes
                        .iter()
                        .any(|(_, node)| node.label() == Some(name)),
                    "{name} must not be offered"
                );
            }
            let owned = accessible_node(&tree, "Night drive", Role::Button);
            accessible_node(&tree, "Night together", Role::Button);
            let mut reached = false;
            for _ in 0..6 {
                let output = draw(
                    &mut app,
                    &mut query,
                    false,
                    vec![keyboard(egui::Key::Tab, egui::Modifiers::NONE)],
                );
                if output.platform_output.accesskit_update.unwrap().focus == owned {
                    reached = true;
                    break;
                }
            }
            assert!(
                reached,
                "Tab must reach the filtered playlist from the search field"
            );
            app.actions.clear();
            draw(
                &mut app,
                &mut query,
                false,
                vec![keyboard(egui::Key::Enter, egui::Modifiers::NONE)],
            );
            assert!(
                matches!(app.actions.as_slice(), [crate::model::Action::AddToPlaylist { playlist_id, items: selected, .. }] if playlist_id == "owned" && selected == &items)
            );
            query = "no such playlist".into();
            let output = draw(&mut app, &mut query, false, vec![]);
            let tree = output.platform_output.accesskit_update.unwrap();
            accessible_node(&tree, "New playlist", Role::Button);
            assert!(output.shapes.iter().any(|shape| matches!(&shape.shape, egui::epaint::Shape::Text(text) if text.galley.job.text == "No matching playlists")));
            app.backend.shutdown();
        }
    }

    /// Typing in the playlist filter chooses the first match, so Enter adds
    /// to it at once; Up and Down move the choice first.
    #[test]
    fn typing_in_the_playlist_filter_chooses_the_first_match() {
        let (ctx, mut app) = accessible_app("playlist-filter-choice");
        app.backend.set_offline(true);
        let owner = app.user_id().unwrap().to_string();
        let make = |id: &str, name: &str| Playlist {
            id: id.into(),
            uri: format!("spotify:playlist:{id}"),
            name: name.into(),
            owner: crate::api::models::Owner {
                id: Some(owner.clone()),
                ..Default::default()
            },
            ..Default::default()
        };
        app.library.playlists = Loadable::Loaded(vec![
            make("drive", "Night drive"),
            make("day", "Daylight"),
            make("walk", "Night walk"),
            make("owls", "Night owls"),
        ]);
        let items = vec![PlayableItem::Track(track(0))];
        let draw = |app: &mut App, query: &mut String, focus: bool, events| {
            let mut output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(760.0, 620.0),
                    )),
                    events,
                    ..Default::default()
                },
                |ui| {
                    let field = crate::ui::widgets::playlist_picker(ui, app, &items, query, None);
                    if focus {
                        field.request_focus();
                    }
                },
            );
            output.textures_delta.clear();
        };
        let added = |app: &App| match app.actions.as_slice() {
            [crate::model::Action::AddToPlaylist { playlist_id, .. }] => Some(playlist_id.clone()),
            [] => None,
            other => panic!("expected one addition, got {other:?}"),
        };
        let key = |key| vec![keyboard(key, egui::Modifiers::NONE)];

        // #given the filter has focus
        let mut query = String::new();
        draw(&mut app, &mut query, true, vec![]);

        // #when a filter is typed and Enter pressed
        draw(
            &mut app,
            &mut query,
            false,
            vec![egui::Event::Text("night".into())],
        );
        draw(&mut app, &mut query, false, key(egui::Key::Enter));

        // #then the first match is added
        assert_eq!(added(&app).as_deref(), Some("drive"));

        // #when Down moves the choice twice and Up once, past both ends
        app.actions.clear();
        let mut query = String::new();
        draw(&mut app, &mut query, true, vec![]);
        draw(
            &mut app,
            &mut query,
            false,
            vec![egui::Event::Text("night".into())],
        );
        draw(&mut app, &mut query, false, key(egui::Key::ArrowUp));
        for _ in 0..3 {
            draw(&mut app, &mut query, false, key(egui::Key::ArrowDown));
        }
        draw(&mut app, &mut query, false, key(egui::Key::ArrowUp));
        assert_eq!(query, "night", "the arrows do not edit the filter");
        draw(&mut app, &mut query, false, key(egui::Key::Enter));

        // #then the choice it reached is added
        assert_eq!(added(&app).as_deref(), Some("walk"));

        // #when the filter changes after a choice was moved
        app.actions.clear();
        let mut query = String::new();
        draw(&mut app, &mut query, true, vec![]);
        draw(
            &mut app,
            &mut query,
            false,
            vec![egui::Event::Text("night".into())],
        );
        draw(&mut app, &mut query, false, key(egui::Key::ArrowDown));
        draw(
            &mut app,
            &mut query,
            false,
            vec![egui::Event::Text(" o".into())],
        );
        draw(&mut app, &mut query, false, key(egui::Key::Enter));

        // #then the choice starts again at the first match
        assert_eq!(added(&app).as_deref(), Some("owls"));

        // #when Enter is pressed with nothing typed
        app.actions.clear();
        let mut query = String::new();
        draw(&mut app, &mut query, true, vec![]);
        draw(&mut app, &mut query, false, key(egui::Key::Enter));

        // #then nothing is chosen for the listener
        assert_eq!(added(&app), None);
        app.backend.shutdown();
    }

    /// In the heart's checklist a click checks a playlist instead of adding
    /// to it, a playlist holding the song starts checked, one not read in
    /// full is marked as unknown rather than lacking it, and Done adds to
    /// the newly checked and takes the song out of the unchecked.
    #[test]
    fn the_heart_checklist_adds_and_removes_only_on_done() {
        use crate::ui::widgets::Mark;
        use egui::accesskit::{Action as AccessibleAction, Role};

        let (ctx, mut app) = accessible_app("playlist-checklist");
        app.backend.set_offline(true);
        let owner = app.user_id().unwrap().to_string();
        let make = |id: &str, name: &str| Playlist {
            id: id.into(),
            uri: format!("spotify:playlist:{id}"),
            name: name.into(),
            owner: crate::api::models::Owner {
                id: Some(owner.clone()),
                ..Default::default()
            },
            ..Default::default()
        };
        app.library.playlists =
            Loadable::Loaded(vec![make("drive", "Night drive"), make("day", "Daylight")]);
        let item = PlayableItem::Track(track(0));
        app.playlist_pages.insert(
            "day".into(),
            PlaylistPage {
                local_additions: [item.uri().to_string()].into(),
                ..PlaylistPage::default()
            },
        );
        let items = vec![item.clone()];
        let mut checks = crate::ui::widgets::PlaylistChecks::new(&app, &item, true);
        assert_eq!(checks.mark("drive"), Mark::Unknown, "never read");
        let mut query = String::new();
        let mut draw = |app: &mut App, events| {
            let mut output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(760.0, 620.0),
                    )),
                    events,
                    ..Default::default()
                },
                |ui| {
                    crate::ui::widgets::playlist_picker(
                        ui,
                        app,
                        &items,
                        &mut query,
                        Some(&mut checks),
                    );
                },
            );
            output.textures_delta.clear();
            output.platform_output.accesskit_update.unwrap()
        };
        let tree = draw(&mut app, vec![]);
        let checked = |tree: &egui::accesskit::TreeUpdate, name: &str| {
            let id = accessible_node(tree, name, Role::CheckBox);
            let node = &tree.nodes.iter().find(|(node, _)| *node == id).unwrap().1;
            node.toggled() == Some(egui::accesskit::Toggled::True)
        };
        assert!(checked(&tree, "Liked Songs"));
        assert!(checked(&tree, "Daylight"), "it holds the song");
        assert!(!checked(&tree, "Night drive"));

        for name in ["Night drive", "Daylight"] {
            let row = accessible_node(&tree, name, Role::CheckBox);
            draw(
                &mut app,
                vec![accessible_action(row, AccessibleAction::Click, None)],
            );
        }
        let tree = draw(&mut app, vec![]);
        assert!(checked(&tree, "Night drive"));
        assert!(!checked(&tree, "Daylight"));
        assert!(app.actions.is_empty(), "nothing changes before Done");

        let changes = checks.changes(&app, &item);
        assert!(matches!(
            changes,
            Some(crate::model::Action::UpdatePlaylists { item: changed, add, remove })
                if changed.uri() == item.uri()
                    && add == [("drive".to_string(), "Night drive".to_string())]
                    && remove == ["day"]
        ));

        app.playlist_pages.insert(
            "drive".into(),
            PlaylistPage {
                items: PagedList {
                    loaded_once: true,
                    next_offset: None,
                    ..Default::default()
                },
                ..PlaylistPage::default()
            },
        );
        let checks = crate::ui::widgets::PlaylistChecks::new(&app, &item, true);
        assert_eq!(checks.mark("drive"), Mark::Unchecked, "all rows read");
        app.backend.shutdown();
    }

    /// The player bar's heart applies its checks on Done, asking about each
    /// playlist it adds to, and a click outside drops them unapplied.
    #[test]
    fn the_hearts_done_applies_its_checks_and_a_click_outside_drops_them() {
        use crate::backend::ApiRequest;
        use egui::accesskit::{Action as AccessibleAction, Role};

        let (ctx, mut app) = accessible_app("heart-checklist-done");
        app.backend.set_offline(true);
        let owner = app.user_id().unwrap().to_string();
        let make = |id: &str, name: &str| Playlist {
            id: id.into(),
            uri: format!("spotify:playlist:{id}"),
            name: name.into(),
            owner: crate::api::models::Owner {
                id: Some(owner.clone()),
                ..Default::default()
            },
            ..Default::default()
        };
        app.library.playlists =
            Loadable::Loaded(vec![make("drive", "Night drive"), make("day", "Daylight")]);
        let click = |app: &mut App, label: &str, role: Role| {
            let tree = accessible_frame(&ctx, app, vec![]);
            let node = accessible_node(&tree, label, role);
            accessible_frame(
                &ctx,
                app,
                vec![accessible_action(node, AccessibleAction::Click, None)],
            );
            // A menu's first frame only measures it.
            accessible_frame(&ctx, app, vec![]);
        };
        // Neither playlist was read in full, so both are checks to make.
        let check_both = |app: &mut App| {
            click(app, "Add to playlist", Role::Button);
            click(app, "Night drive", Role::CheckBox);
            click(app, "Daylight", Role::CheckBox);
        };
        let asked = |app: &App| -> Vec<String> {
            app.backend
                .take_playlist_add_requests()
                .into_iter()
                .filter_map(|request| match request {
                    ApiRequest::CheckPlaylistDuplicates { playlist_id, .. } => Some(playlist_id),
                    _ => None,
                })
                .collect()
        };
        accessible_frame(&ctx, &mut app, vec![]);
        let now = app.now_playing().unwrap().uri;
        assert_eq!(app.is_saved(&now), Some(true));

        check_both(&mut app);
        // The margin at the bar's left edge, beside the cover.
        let outside = egui::pos2(6.0, 796.0);
        accessible_frame(
            &ctx,
            &mut app,
            pointer_click(outside, egui::PointerButton::Primary),
        );
        accessible_frame(&ctx, &mut app, vec![]);
        assert!(asked(&app).is_empty(), "a click outside changes nothing");

        // Kept checks would uncheck both here, and Done would ask nothing.
        check_both(&mut app);
        click(&mut app, "Done", Role::Button);
        assert_eq!(asked(&app), ["drive", "day"]);
        assert_eq!(app.is_saved(&now), Some(true), "it stays liked");
        app.backend.shutdown();
    }

    #[test]
    fn play_next_menus_queue_the_chosen_rows_only_for_local_playback() {
        for multiple in [false, true] {
            for local in [false, true] {
                let (ctx, mut app) = accessible_app(&format!("play-next-{multiple}-{local}"));
                let queued = seed_queued_songs(&mut app);
                if !local {
                    app.local.playback = crate::player::Playback::Stopped;
                    app.local_ready = false;
                }
                let songs: Vec<_> = if multiple { vec![2, 1, 2] } else { vec![2] }
                    .into_iter()
                    .map(|index| PlayableItem::Track(track(index)))
                    .collect();
                let draw = |app: &mut App, events| {
                    let mut output = ctx.run_ui(
                        egui::RawInput {
                            screen_rect: Some(egui::Rect::from_min_size(
                                egui::Pos2::ZERO,
                                egui::vec2(760.0, 620.0),
                            )),
                            events,
                            ..Default::default()
                        },
                        |ui| {
                            if multiple {
                                crate::ui::widgets::picked_menu(ui, app, &songs, &[], None);
                            } else {
                                crate::ui::widgets::item_menu(ui, app, &songs[0], None, None);
                            }
                        },
                    );
                    output.textures_delta.clear();
                    output
                };
                draw(&mut app, vec![]);
                let output = draw(&mut app, vec![]);
                let node = output
                    .platform_output
                    .accesskit_update
                    .as_ref()
                    .unwrap()
                    .nodes
                    .iter()
                    .find(|(_, node)| node.label() == Some("Play next"))
                    .expect("Play next is present in both song menus")
                    .1
                    .clone();
                assert_eq!(node.is_disabled(), !local);
                let bounds = node.bounds().unwrap();
                let pos = egui::pos2(
                    (bounds.x0 + 20.0) as f32,
                    ((bounds.y0 + bounds.y1) / 2.0) as f32,
                );
                app.actions.clear();
                draw(&mut app, pointer_click(pos, egui::PointerButton::Primary));
                assert_eq!(app.manual_queue, queued, "drawing only emits an action");
                if local {
                    let actions = std::mem::take(&mut app.actions);
                    assert!(
                        matches!(actions.as_slice(), [Action::PlayNext { items }] if items == &songs)
                    );
                    for action in actions {
                        app.apply(action, &ctx);
                    }
                    let expected: Vec<_> = songs
                        .iter()
                        .map(|item| item.uri().to_string())
                        .chain(queued)
                        .collect();
                    assert_eq!(app.manual_queue, expected);
                } else {
                    assert!(
                        app.actions.is_empty(),
                        "a disabled entry must not append remotely"
                    );
                }
                app.backend.shutdown();
            }
        }
    }

    #[test]
    fn playlist_submenu_keeps_typing_and_resets_after_the_parent_closes() {
        use egui::accesskit::{Action, Role};
        let (ctx, mut app) = accessible_app("playlist-submenu");
        app.backend.set_offline(true);
        let songs = vec![PlayableItem::Track(track(0))];
        let draw = |app: &mut App, show_parent: bool, events| {
            let mut output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(760.0, 620.0),
                    )),
                    events,
                    ..Default::default()
                },
                |ui| {
                    if show_parent {
                        crate::ui::widgets::picked_menu(ui, app, &songs, &[], None);
                    }
                },
            );
            output.textures_delta.clear();
            output
        };
        let tree = draw(&mut app, true, vec![])
            .platform_output
            .accesskit_update
            .unwrap();
        let add = accessible_node(&tree, "Add to playlist", Role::Button);
        let open = || vec![accessible_action(add, Action::Click, None)];
        draw(&mut app, true, open());
        draw(&mut app, true, vec![]);
        let tree = draw(&mut app, true, vec![egui::Event::Text("night".into())])
            .platform_output
            .accesskit_update
            .unwrap();
        assert!(egui::Popup::is_any_open(&ctx));
        assert!(
            tree.nodes
                .iter()
                .any(|(_, node)| node.value() == Some("night"))
        );
        accessible_node(&tree, "Late night focus", Role::Button);
        assert!(
            !tree
                .nodes
                .iter()
                .any(|(_, node)| node.label() == Some("Sunday morning"))
        );
        draw(
            &mut app,
            true,
            vec![keyboard(egui::Key::Escape, egui::Modifiers::NONE)],
        );
        assert!(!egui::Popup::is_any_open(&ctx));
        // A closed outer context menu no longer draws its submenu at all.
        draw(&mut app, false, vec![]);
        draw(&mut app, true, vec![]);
        draw(&mut app, true, open());
        let tree = draw(&mut app, true, vec![])
            .platform_output
            .accesskit_update
            .unwrap();
        accessible_node(&tree, "Sunday morning", Role::Button);
        assert!(
            !tree
                .nodes
                .iter()
                .any(|(_, node)| node.value() == Some("night"))
        );
        app.backend.shutdown();
    }

    #[test]
    fn add_to_playlist_lists_the_playlists_already_holding_the_song_first() {
        use egui::accesskit::{Action, Role};
        let (ctx, mut app) = accessible_app("playlist-submenu-already-in");
        app.backend.set_offline(true);
        // The open playlist, Late night focus, holds the first song.
        let songs = vec![PlayableItem::Track(track(0))];
        let draw = |app: &mut App, events| {
            let mut output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(900.0, 900.0),
                    )),
                    events,
                    ..Default::default()
                },
                |ui| crate::ui::widgets::picked_menu(ui, app, &songs, &[], None),
            );
            output.textures_delta.clear();
            output.platform_output.accesskit_update.unwrap()
        };
        let tree = draw(&mut app, vec![]);
        let add = accessible_node(&tree, "Add to playlist", Role::Button);
        draw(&mut app, vec![accessible_action(add, Action::Click, None)]);
        draw(&mut app, vec![]);
        let tree = draw(&mut app, vec![]);
        let top = |label: &str| {
            tree.nodes
                .iter()
                .find(|(_, node)| node.label() == Some(label) || node.value() == Some(label))
                .and_then(|(_, node)| node.bounds())
                .unwrap_or_else(|| panic!("missing {label:?}"))
                .y0
        };
        assert!(top("Already in") < top("Late night focus"));
        for other in ["Sunday morning", "Berlin nights"] {
            assert!(
                top("Late night focus") < top(other),
                "the playlist holding the song leads {other}"
            );
        }
        app.backend.shutdown();
    }

    #[test]
    fn playlist_submenu_stays_open_for_a_click_in_its_filter_and_grows_back_when_cleared() {
        use egui::accesskit::{Action, Role};
        let (ctx, mut app) = accessible_app("playlist-submenu-click");
        app.backend.set_offline(true);
        // A song no playlist holds, so the menu keeps the size it opened at.
        let songs = vec![PlayableItem::Track(Track {
            uri: "spotify:track:held-nowhere".into(),
            ..track(0)
        })];
        let draw = |app: &mut App, events| {
            let mut output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(760.0, 620.0),
                    )),
                    events,
                    ..Default::default()
                },
                |ui| crate::ui::widgets::picked_menu(ui, app, &songs, &[], None),
            );
            output.textures_delta.clear();
            output.platform_output.accesskit_update.unwrap()
        };
        let tree = draw(&mut app, vec![]);
        let add = accessible_node(&tree, "Add to playlist", Role::Button);
        draw(&mut app, vec![accessible_action(add, Action::Click, None)]);
        draw(&mut app, vec![]);
        let tree = draw(&mut app, vec![]);
        let field = tree
            .nodes
            .iter()
            .find(|(_, node)| node.label() == Some("Filter playlists"))
            .and_then(|(_, node)| node.bounds())
            .expect("the playlist filter");
        let center = egui::pos2(
            ((field.x0 + field.x1) / 2.0) as f32,
            ((field.y0 + field.y1) / 2.0) as f32,
        );
        let height = || {
            let layer = ctx.layer_id_at(center).expect("the submenu's layer");
            ctx.memory(|memory| memory.area_rect(layer.id))
                .expect("the submenu's area")
                .height()
        };
        let full = height();

        // #when the filter field is clicked
        draw(
            &mut app,
            pointer_click(center, egui::PointerButton::Primary),
        );
        let tree = draw(&mut app, vec![]);

        // #then the submenu stays open with every playlist
        assert!(egui::Popup::is_any_open(&ctx));
        accessible_node(&tree, "Sunday morning", Role::Button);

        // #when a filter narrows the list and is then cleared
        draw(&mut app, vec![egui::Event::Text("night".into())]);
        draw(&mut app, vec![]);
        assert!(height() < full, "the filter shrinks the submenu");
        draw(
            &mut app,
            vec![keyboard(egui::Key::Backspace, egui::Modifiers::NONE); 5],
        );
        draw(&mut app, vec![]);
        draw(&mut app, vec![]);

        // #then the submenu grows back to its full height
        assert_eq!(height(), full);
        app.backend.shutdown();
    }

    #[test]
    fn an_empty_search_half_is_not_reported_as_no_results_while_the_other_waits_or_fails() {
        let (ctx, mut app) = accessible_app("partial-search-status");
        app.search.committed = "new query".into();
        app.search.results = Loadable::Loaded(SearchResults::default());
        for pending in [true, false] {
            app.search.catalogue_pending = pending;
            app.search.error = (!pending).then(|| "Search: network error".into());
            search_frame(&ctx, &mut app, vec![]);
            let text = search_frame(&ctx, &mut app, vec![]);
            assert!(!text.iter().any(|(label, _)| label.contains("No results")));
            if !pending {
                assert!(
                    text.iter()
                        .any(|(label, _)| label.contains("network error"))
                );
            }
        }
        app.backend.shutdown();
    }

    fn search_frame(
        ctx: &egui::Context,
        app: &mut App,
        events: Vec<egui::Event>,
    ) -> Vec<(String, egui::Rect)> {
        view_frame(ctx, app, events, crate::ui::search::show)
    }

    /// Beside an artist line shorter than the title, the player bar's empty
    /// space is the visualizer's control (#979), and the words keep their
    /// links.
    #[test]
    fn a_click_beside_the_playing_artist_changes_the_visualizer() {
        use crate::player::{LocalState, LocalTrack, Playback};

        let (ctx, mut app) = accessible_app("player-bar-beside-artist");
        app.settings.player_bar_vis_click = true;
        app.local = LocalState {
            playback: Playback::Playing,
            track: Some(LocalTrack {
                uri: "spotify:track:long".into(),
                title: "A song with a rather long title".into(),
                artists: vec![ArtistRef {
                    id: Some("short".into()),
                    name: "Abba".into(),
                    uri: Some("spotify:artist:short".into()),
                }],
                duration_ms: 200_000,
                ..LocalTrack::default()
            }),
            ..LocalState::default()
        };
        let view = crate::ui::player_bar::show;
        view_frame(&ctx, &mut app, vec![], view);
        let text = view_frame(&ctx, &mut app, vec![], view);
        let rect = |label: &str| text.iter().find(|(text, _)| text == label).unwrap().1;
        let title = rect("A song with a rather long title");
        let artist = rect("Abba");
        assert!(title.right() > artist.right() + 40.0);

        app.actions.clear();
        let beside = egui::pos2((artist.right() + title.right()) / 2.0, artist.center().y);
        view_frame(
            &ctx,
            &mut app,
            pointer_click(beside, egui::PointerButton::Primary),
            view,
        );
        assert!(
            matches!(app.actions.as_slice(), [Action::CyclePlayerBarVis]),
            "{:?}",
            app.actions
        );

        app.actions.clear();
        view_frame(
            &ctx,
            &mut app,
            pointer_click(artist.center(), egui::PointerButton::Primary),
            view,
        );
        assert!(
            matches!(app.actions.as_slice(), [Action::Open(Page::Artist(id))] if id == "short"),
            "{:?}",
            app.actions
        );
        app.backend.shutdown();
    }

    #[test]
    fn playing_artist_links_work_before_web_metadata_and_after_focus_returns() {
        use crate::player::{LocalState, LocalTrack, Playback};

        let (ctx, mut app) = accessible_app("playing-artist-links");
        let artists = vec![
            ArtistRef {
                id: Some("first".into()),
                name: "Tyler, the Creator".into(),
                uri: Some("spotify:artist:first".into()),
            },
            ArtistRef {
                id: Some("guest".into()),
                name: "Guest".into(),
                uri: Some("spotify:artist:guest".into()),
            },
        ];
        app.local = LocalState {
            playback: Playback::Playing,
            track: Some(LocalTrack {
                uri: "spotify:track:uncached".into(),
                title: "Song".into(),
                artists: artists.clone(),
                duration_ms: 200_000,
                ..LocalTrack::default()
            }),
            ..LocalState::default()
        };
        app.track_cache.clear();
        let view = crate::ui::player_bar::show;
        for cached in [false, true] {
            if cached {
                // A partial response must not turn working links back into text.
                app.track_cache.insert("uncached".into(), Track::default());
            }
            view_frame(&ctx, &mut app, vec![], view);
            let text = view_frame(&ctx, &mut app, vec![], view);
            for artist in &artists {
                let pos = text
                    .iter()
                    .find(|(text, _)| text == &artist.name)
                    .unwrap()
                    .1
                    .center();
                app.actions.clear();
                view_frame(
                    &ctx,
                    &mut app,
                    pointer_click(pos, egui::PointerButton::Primary),
                    view,
                );
                assert!(
                    matches!(app.actions.as_slice(), [Action::Open(Page::Artist(id))] if Some(id) == artist.id.as_ref())
                );
            }
            view_frame(
                &ctx,
                &mut app,
                vec![egui::Event::WindowFocused(false), egui::Event::PointerGone],
                view,
            );
            view_frame(&ctx, &mut app, vec![egui::Event::WindowFocused(true)], view);
        }
        app.backend.shutdown();
    }

    #[test]
    fn compact_track_rows_leave_a_gap_before_the_added_date_separator() {
        fn rows(app: &mut App, ui: &mut egui::Ui) {
            use crate::model::RowContext;
            use crate::ui::widgets::{TrackRow, track_row};
            ui.set_max_width(520.0);
            for count in 1..=2 {
                let mut song = track(count);
                song.artists = (0..count)
                    .map(|index| ArtistRef {
                        id: Some(format!("artist-{index}")),
                        name: format!("Artist {index}"),
                        uri: Some(format!("spotify:artist:artist-{index}")),
                    })
                    .collect();
                let item = PlayableItem::Track(song);
                let context = RowContext::Uris(std::sync::Arc::from([item.uri().to_owned()]));
                track_row(
                    ui,
                    app,
                    TrackRow {
                        index: count,
                        number: Some(count),
                        item: &item,
                        context: &context,
                        show_cover: false,
                        show_album: false,
                        added_at: Some("2026-01-01T00:00:00Z"),
                        added_by: None,
                        show_added_by: false,
                        show_plays: false,
                        compact: false,
                        thin: true,
                        shift: 0.0,
                        picked: false,
                        picked_songs: &[],
                        pickable: false,
                        picked_positions: &[],
                        position: None,
                        sync: None,
                        repeats: &[],
                    },
                );
            }
        }
        let (ctx, mut app) = accessible_app("compact-artist-date-gap");
        for palette in [
            crate::theme::Palette::dark(),
            crate::theme::Palette::light(),
        ] {
            app.palette = palette;
            crate::theme::apply(&ctx, &palette);
            view_frame(&ctx, &mut app, vec![], rows);
            let text = view_frame(&ctx, &mut app, vec![], rows);
            for (label, artist) in text
                .iter()
                .filter(|(label, _)| label.starts_with("Artist "))
            {
                let separator = text.iter().find(|(label, rect)| {
                    label == "•"
                        && (rect.center().y - artist.center().y).abs() < 3.0
                        && rect.left() >= artist.right() - 0.1
                });
                // Only the last artist in each row borders the date separator.
                if let Some((_, separator)) = separator {
                    let gap = separator.left() - artist.right();
                    assert!(
                        gap >= 5.9,
                        "{label} needs a gap before the date bullet, got {gap}"
                    );
                }
            }
            assert_eq!(text.iter().filter(|(label, _)| label == "•").count(), 4);
        }
        app.backend.shutdown();
    }

    fn view_frame(
        ctx: &egui::Context,
        app: &mut App,
        events: Vec<egui::Event>,
        view: fn(&mut App, &mut egui::Ui),
    ) -> Vec<(String, egui::Rect)> {
        view_frame_sized(ctx, app, events, view, egui::vec2(1280.0, 2200.0))
    }

    fn view_frame_sized(
        ctx: &egui::Context,
        app: &mut App,
        events: Vec<egui::Event>,
        view: fn(&mut App, &mut egui::Ui),
        size: egui::Vec2,
    ) -> Vec<(String, egui::Rect)> {
        let mut output = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
                events,
                ..Default::default()
            },
            |ui| view(app, ui),
        );
        output.textures_delta.clear();
        fn walk(shape: &egui::epaint::Shape, text: &mut Vec<(String, egui::Rect)>) {
            match shape {
                egui::epaint::Shape::Text(shape) => text.push((
                    shape.galley.job.text.clone(),
                    shape.galley.rect.translate(shape.pos.to_vec2()),
                )),
                egui::epaint::Shape::Vec(shapes) => {
                    shapes.iter().for_each(|shape| walk(shape, text));
                }
                _ => {}
            }
        }
        let mut text = Vec::new();
        for shape in &output.shapes {
            walk(&shape.shape, &mut text);
        }
        text
    }

    /// `--demo-show rtl` fills the playlist with right-to-left titles, which
    /// the page hands to layout in the order they were typed.
    /// A local file the folder holds plays; one it does not hold, or any
    /// local file without a folder, stays unavailable (#3).
    #[cfg(feature = "demo")]
    #[test]
    fn local_rows_play_only_from_the_folder() {
        let rows = |app: &App| -> Vec<bool> {
            app.playlist_pages["pl1"].items.items[..5]
                .iter()
                .map(|row| app.row_playable(row.playable().unwrap()))
                .collect()
        };
        let (_, mut app) = accessible_app("local-rows");
        apply_flags(&mut app, Some("playlist:pl1"), Some("local-rows"));
        assert_eq!(rows(&app), [true, true, false, true, false]);
        let (_, mut app) = accessible_app("local-files");
        apply_flags(&mut app, Some("playlist:pl1"), Some("local-files"));
        assert_eq!(rows(&app), [true, true, true, true, false]);
    }

    #[cfg(feature = "demo")]
    #[test]
    fn the_rtl_demo_shows_right_to_left_titles() {
        fn playlist(app: &mut App, ui: &mut egui::Ui) {
            crate::ui::collection::playlist(app, ui, "pl1");
        }
        let (ctx, mut app) = accessible_app("rtl-titles");
        apply_flags(&mut app, Some("playlist:pl1"), Some("rtl"));
        view_frame(&ctx, &mut app, vec![], playlist);
        let painted = view_frame(&ctx, &mut app, vec![], playlist);
        for (title, artist, _) in RTL_TRACKS {
            assert!(
                painted.iter().any(|(text, _)| text == title),
                "{title} is not drawn"
            );
            assert!(
                painted.iter().any(|(text, _)| text.contains(artist)),
                "{artist} is not drawn"
            );
        }
        app.backend.shutdown();
    }

    /// Emoji titles keep their own text: the colour pictures are painted
    /// over hidden glyphs, so layout, copying and screen readers see the
    /// title exactly as Spotify sent it.
    #[cfg(feature = "demo")]
    #[test]
    fn emoji_titles_are_drawn_whole() {
        fn playlist(app: &mut App, ui: &mut egui::Ui) {
            crate::ui::collection::playlist(app, ui, "pl1");
        }
        let (ctx, mut app) = accessible_app("emoji-titles");
        apply_flags(&mut app, Some("playlist:pl1"), Some("emoji"));
        view_frame(&ctx, &mut app, vec![], playlist);
        let painted = view_frame(&ctx, &mut app, vec![], playlist);
        for title in ["Road Trip 🚗💨", "Family 👨‍👩‍👧 Sunday", "🇮🇹 Estate"] {
            assert!(
                painted.iter().any(|(text, _)| text == title),
                "{title} is not drawn"
            );
        }
        app.backend.shutdown();
    }

    /// Spotify's own mixes carry only the epoch it stamps on dates it never
    /// recorded: their table has no Date added column, and the album names
    /// sit under their heading rather than a column's width to its right.
    #[cfg(feature = "demo")]
    #[test]
    fn an_undated_mix_has_no_date_added_column() {
        fn playlist(app: &mut App, ui: &mut egui::Ui) {
            crate::ui::collection::playlist(app, ui, "pl0");
        }
        let left_of = |painted: &[(String, egui::Rect)], label: &str| {
            painted
                .iter()
                .find(|(text, _)| text == label)
                .map(|(_, rect)| rect.left())
        };
        let render = |name: &str, show: Option<&str>| {
            let (ctx, mut app) = accessible_app(name);
            apply_flags(&mut app, Some("playlist:pl0"), show);
            view_frame(&ctx, &mut app, vec![], playlist);
            let painted = view_frame(&ctx, &mut app, vec![], playlist);
            let first_album = match &app.playlist_pages["pl0"].items.items[0].item {
                Some(PlayableItem::Track(track)) => track.album.clone().expect("an album").name,
                _ => panic!("the demo playlist starts with a song"),
            };
            app.backend.shutdown();
            (painted, first_album)
        };

        // #given the dated demo playlist
        let (painted, _) = render("dated-mix", None);
        assert!(
            left_of(&painted, "DATE ADDED").is_some(),
            "a dated playlist has the column"
        );

        // #when every song carries the epoch
        let (painted, first_album) = render("undated-mix", Some("undated-mix"));

        // #then there is no column, and the album names line up with their heading
        assert_eq!(left_of(&painted, "DATE ADDED"), None);
        let heading = left_of(&painted, "ALBUM").expect("the album heading");
        let album = left_of(&painted, &first_album).expect("the first song's album");
        assert!(
            (heading - album).abs() < 1.0,
            "album heading at {heading}, album names at {album}"
        );
    }

    /// The horizon glow draws in its own layer while a song plays here and
    /// the window is in front; behind another window it draws nothing and,
    /// with the bar's own visualizer off, asks for no frames.
    #[cfg(feature = "demo")]
    #[test]
    fn the_horizon_glow_draws_only_in_front_and_playing() {
        use crate::settings::PlayerBarVis;
        let (ctx, mut app) = accessible_app("horizon-glow");
        apply_flags(&mut app, None, Some("player-bar-spectrum"));
        app.settings.player_bar_vis = PlayerBarVis::Off;
        app.settings.horizon_glow = true;
        // Only the player bar is drawn, along the window's foot: anything
        // well above its top edge is the glow.
        let bar_top = 800.0 - app.settings.player_bar_height;
        let draw = |app: &mut App, focused: bool| {
            let mut input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(1280.0, 800.0),
                )),
                ..Default::default()
            };
            input
                .viewports
                .entry(egui::ViewportId::ROOT)
                .or_default()
                .focused = Some(focused);
            let mut output = ctx.run_ui(input, |ui| crate::ui::player_bar::show(app, ui));
            output.textures_delta.clear();
            output
        };
        let glows = |output: &egui::FullOutput| {
            output.shapes.iter().any(|shape| {
                matches!(&shape.shape, egui::Shape::Mesh(mesh)
                    if mesh.vertices.iter().any(|vertex| vertex.pos.y < bar_top - 2.0))
            })
        };
        let wants_frames = |output: &egui::FullOutput| {
            output
                .viewport_output
                .get(&egui::ViewportId::ROOT)
                .is_some_and(|viewport| {
                    viewport.repaint_delay < std::time::Duration::from_millis(100)
                })
        };

        // #given a song playing here, the window in front
        draw(&mut app, true);
        std::thread::sleep(std::time::Duration::from_millis(50));
        let output = draw(&mut app, true);
        assert!(glows(&output), "the glow is drawn");
        assert!(wants_frames(&output));

        // #when another window is in front
        draw(&mut app, false);
        let output = draw(&mut app, false);
        assert!(!glows(&output), "no glow behind another window");
        assert!(!wants_frames(&output), "and no frames for it");

        // #when it is turned off
        app.settings.horizon_glow = false;
        let output = draw(&mut app, true);
        assert!(!glows(&output));
        app.backend.shutdown();
    }

    /// The player bar's visualizer draws only when chosen and while the
    /// song plays on this computer, and asks for frames only then.
    #[cfg(feature = "demo")]
    #[test]
    fn the_player_bar_visualizer_moves_only_when_chosen_and_playing() {
        use crate::settings::PlayerBarVis;
        let (ctx, mut app) = accessible_app("player-bar-vis");
        // The horizon glow is a visualizer of its own, with its own test.
        app.settings.horizon_glow = false;
        let draw = |app: &mut App| {
            let mut output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(1280.0, 800.0),
                    )),
                    ..Default::default()
                },
                |ui| crate::ui::player_bar::show(app, ui),
            );
            output.textures_delta.clear();
            output
        };
        // Both draw an untextured mesh; the waveform also strokes its line
        // in many short runs.
        let lines = |output: &egui::FullOutput| {
            output
                .shapes
                .iter()
                .filter(|shape| matches!(&shape.shape, egui::Shape::Path(_)))
                .count()
        };
        let drawn = |output: &egui::FullOutput| {
            output.shapes.iter().any(|shape| {
                matches!(&shape.shape, egui::Shape::Mesh(mesh)
                    if mesh.texture_id == egui::TextureId::default() && !mesh.vertices.is_empty())
            })
        };
        let spectrum = |output: &egui::FullOutput| drawn(output) && lines(output) < 20;
        let waveform = |output: &egui::FullOutput| drawn(output) && lines(output) >= 20;
        let wants_frames = |output: &egui::FullOutput| {
            output
                .viewport_output
                .get(&egui::ViewportId::ROOT)
                .is_some_and(|viewport| {
                    viewport.repaint_delay < std::time::Duration::from_millis(100)
                })
        };

        // #given a song playing here with the spectrum chosen
        apply_flags(&mut app, None, Some("player-bar-spectrum"));
        draw(&mut app);
        let output = draw(&mut app);
        assert!(spectrum(&output), "the spectrum is drawn");
        assert!(wants_frames(&output));

        // #when the waveform is chosen
        app.settings.player_bar_vis = PlayerBarVis::Waveform;
        let output = draw(&mut app);
        assert!(waveform(&output), "the waveform is drawn");
        assert!(!spectrum(&output));

        // #when it is turned off
        app.settings.player_bar_vis = PlayerBarVis::Off;
        let output = draw(&mut app);
        assert!(!drawn(&output));
        assert!(!wants_frames(&output), "nothing to animate");

        // #when the song is paused
        app.settings.player_bar_vis = PlayerBarVis::Waveform;
        app.local.playback = crate::player::Playback::Paused;
        let output = draw(&mut app);
        assert!(!waveform(&output), "a paused song is still");
        app.backend.shutdown();
    }

    /// A click on the player bar's empty space moves the visualizer to its
    /// next mode, and a click on a control does not.
    #[cfg(feature = "demo")]
    #[test]
    fn clicking_the_player_bars_empty_space_cycles_the_visualizer() {
        let (ctx, mut app) = accessible_app("player-bar-cycle");
        let draw = |app: &mut App, events: Vec<egui::Event>| {
            let mut output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(1280.0, 800.0),
                    )),
                    events,
                    ..Default::default()
                },
                |ui| crate::ui::player_bar::show(app, ui),
            );
            output.textures_delta.clear();
        };
        draw(&mut app, vec![]);
        // The margin at the bar's left edge, beside the cover.
        let empty = egui::pos2(6.0, 796.0);
        draw(&mut app, pointer_click(empty, egui::PointerButton::Primary));
        assert!(
            app.actions
                .iter()
                .any(|action| matches!(action, Action::CyclePlayerBarVis))
        );

        app.actions.clear();
        app.settings.player_bar_vis_click = false;
        draw(&mut app, pointer_click(empty, egui::PointerButton::Primary));
        assert!(
            !app.actions
                .iter()
                .any(|action| matches!(action, Action::CyclePlayerBarVis))
        );
        app.settings.player_bar_vis_click = true;

        // The play button, in the middle of the bar, is still the play button.
        app.actions.clear();
        let play = egui::pos2(127.0, 800.0 - crate::settings::PLAYER_BAR_HEIGHTS.0 / 2.0);
        draw(&mut app, pointer_click(play, egui::PointerButton::Primary));
        assert!(
            !app.actions
                .iter()
                .any(|action| matches!(action, Action::CyclePlayerBarVis)),
            "{:?}",
            app.actions
        );
        app.backend.shutdown();
    }

    /// The player bar's controls never cover each other: side by side in a
    /// computer's window, stacked at a phone's width, and on screen in both.
    #[cfg(feature = "demo")]
    #[test]
    fn the_player_bar_controls_never_overlap() {
        use egui::accesskit::Role;
        // The main window is never narrow enough to stack.
        assert_eq!(
            crate::ui::player_bar::height_for(
                crate::settings::PLAYER_BAR_HEIGHTS.0,
                egui::vec2(
                    crate::window::MAIN_MIN_SIZE[0],
                    crate::window::MAIN_MIN_SIZE[1]
                ),
            ),
            crate::settings::PLAYER_BAR_HEIGHTS.0
        );
        let (ctx, mut app) = accessible_app("player-bar-overlap");
        for width in [360.0, 411.0, 599.0, 760.0, 1280.0] {
            let bar = crate::ui::player_bar::height_for(
                app.settings.player_bar_height,
                egui::vec2(width, 800.0),
            );
            let mut found = Vec::new();
            for _ in 0..3 {
                let mut output = ctx.run_ui(
                    egui::RawInput {
                        screen_rect: Some(egui::Rect::from_min_size(
                            egui::Pos2::ZERO,
                            egui::vec2(width, 800.0),
                        )),
                        ..Default::default()
                    },
                    |ui| crate::ui::player_bar::show(&mut app, ui),
                );
                output.textures_delta.clear();
                let tree = output.platform_output.accesskit_update.expect("tree");
                found = tree
                    .nodes
                    .iter()
                    .filter(|(_, node)| {
                        matches!(node.role(), Role::Button | Role::CheckBox | Role::Slider)
                    })
                    .filter_map(|(_, node)| {
                        let label = node.label()?.to_owned();
                        let bounds = node.bounds()?;
                        (bounds.y0 >= f64::from(800.0 - bar) - 0.5).then_some((label, bounds))
                    })
                    .collect::<Vec<_>>();
            }
            // Shuffle to Repeat, the progress, mute and devices; the
            // volume where there's room, and a phone's pane tiles.
            assert!(found.len() >= 8, "{width}: {found:?}");
            // A computer's sleep timer is in the top bar, not here.
            if width >= 760.0 {
                assert!(
                    !found.iter().any(|(label, _)| label == "Sleep timer"),
                    "{width}: {found:?}"
                );
            }
            for (label, bounds) in &found {
                assert!(
                    bounds.x0 >= 0.0 && bounds.x1 <= f64::from(width) && bounds.y1 <= 800.0,
                    "{width}: {label} off screen at {bounds:?}"
                );
            }
            for (index, (a, first)) in found.iter().enumerate() {
                for (b, second) in &found[index + 1..] {
                    let apart = first.x1 <= second.x0 + 0.5
                        || second.x1 <= first.x0 + 0.5
                        || first.y1 <= second.y0 + 0.5
                        || second.y1 <= first.y0 + 0.5;
                    assert!(apart, "{width}: {a} {first:?} covers {b} {second:?}");
                }
            }
        }
        app.backend.shutdown();
    }

    /// The play buttons sit left of the song, or right of everything when
    /// she picks that; the lyrics, queue and listening activity tiles are in
    /// the title bar; and a drag on the bar's top edge sets its height,
    /// which a double click puts back.
    #[cfg(feature = "demo")]
    #[test]
    fn the_player_bar_follows_her_layout_and_height() {
        use egui::accesskit::Role;
        let (ctx, mut app) = accessible_app("player-bar-layout");
        let bounds = |tree: &egui::accesskit::TreeUpdate, label: &str, role: Role| {
            let id = accessible_node(tree, label, role);
            let node = &tree.nodes.iter().find(|(node, _)| *node == id).unwrap().1;
            node.bounds().unwrap()
        };
        accessible_frame(&ctx, &mut app, vec![]);
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        let play = bounds(&tree, "Pause", Role::Button);
        let seek = bounds(&tree, "Playback position (%)", Role::Slider);
        let volume = bounds(&tree, "Volume (%)", Role::Slider);
        assert!(play.x1 < 300.0 && play.x1 < seek.x0, "{play:?} {seek:?}");
        assert!(seek.x1 < volume.x0);
        let typed = bounds(&tree, "Type a volume (%)", Role::TextInput);
        assert!(
            volume.x1 <= typed.x0,
            "the percent box beside the triangle: {typed:?}"
        );
        let bar = crate::settings::PLAYER_BAR_HEIGHTS.0;
        for pane in ["Lyrics", "Queue", "Listening activity"] {
            assert!(bounds(&tree, pane, Role::CheckBox).y1 <= 80.0, "{pane}");
        }

        app.settings.transport_side = crate::settings::TransportSide::Right;
        accessible_frame(&ctx, &mut app, vec![]);
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        let play = bounds(&tree, "Pause", Role::Button);
        let volume = bounds(&tree, "Volume (%)", Role::Slider);
        assert!(play.x0 > volume.x1 && play.x1 > 1100.0, "{play:?}");
        app.settings.transport_side = crate::settings::TransportSide::Left;

        // A drag up from the top edge makes the bar taller.
        let edge = egui::pos2(900.0, 800.0 - bar + 1.0);
        let press = |pos: egui::Pos2, pressed: bool| egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        frame_events(&ctx, &mut app, vec![egui::Event::PointerMoved(edge)]);
        frame_events(&ctx, &mut app, vec![press(edge, true)]);
        for step in 1..=6 {
            let at = edge - egui::vec2(0.0, 10.0 * step as f32);
            frame_events(&ctx, &mut app, vec![egui::Event::PointerMoved(at)]);
        }
        frame_events(
            &ctx,
            &mut app,
            vec![press(edge - egui::vec2(0.0, 60.0), false)],
        );
        assert!((app.settings.player_bar_height - (bar + 60.0)).abs() < 1.0);

        // A double click on the edge puts it back.
        let top = egui::pos2(900.0, 800.0 - bar - 60.0 + 1.0);
        frame_events(&ctx, &mut app, vec![egui::Event::PointerMoved(top)]);
        for _ in 0..2 {
            frame_events(&ctx, &mut app, vec![press(top, true)]);
            frame_events(&ctx, &mut app, vec![press(top, false)]);
        }
        assert_eq!(app.settings.player_bar_height, bar);
        app.backend.shutdown();
    }

    /// Every labelled node of the last frame with `label`, its bounds and
    /// whether it is greyed.
    fn labelled_nodes(
        tree: &egui::accesskit::TreeUpdate,
        label: &str,
    ) -> Vec<(egui::accesskit::NodeId, egui::Rect, bool)> {
        tree.nodes
            .iter()
            .filter(|(_, node)| node.label() == Some(label))
            .filter_map(|(id, node)| {
                let bounds = node.bounds()?;
                Some((
                    *id,
                    egui::Rect::from_min_max(
                        egui::pos2(bounds.x0 as f32, bounds.y0 as f32),
                        egui::pos2(bounds.x1 as f32, bounds.y1 as f32),
                    ),
                    node.is_disabled(),
                ))
            })
            .collect()
    }

    /// Round 177: past the loop button the bar reads heart, add, cover and
    /// words; the add button opens the playlist checklist for the song;
    /// the arrow over the cover docks it large and, in the same spot,
    /// puts it back.
    #[test]
    fn the_bar_reads_loop_heart_add_cover_and_the_cover_arrow_toggles() {
        use egui::accesskit::Action as AccessibleAction;
        let (ctx, mut app) = accessible_app("player-bar-song-order");
        app.settings.art_expanded = false;
        app.settings.sidebar_visible = true;
        accessible_frame(&ctx, &mut app, vec![]);
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        let bar_top = 800.0 - app.settings.player_bar_height;
        let in_bar = |label: &str| {
            labelled_nodes(&tree, label)
                .into_iter()
                .find(|(_, rect, _)| rect.top() >= bar_top)
                .map(|(id, rect, _)| (id, rect))
        };
        let repeat = in_bar("Repeat").expect("the loop button").1;
        let heart = in_bar("Add to playlist")
            .or_else(|| in_bar("Save to Liked Songs"))
            .expect("the heart")
            .1;
        let (add_id, add) = in_bar("Add this song to a playlist").expect("the add button");
        let title = app.now_playing().unwrap().title;
        let words = in_bar(&title).expect("the title").1;
        assert!(repeat.right() < heart.left(), "{repeat:?} {heart:?}");
        assert!(heart.right() < add.left(), "{heart:?} {add:?}");
        assert!(add.right() + 80.0 < words.left(), "the cover between: {add:?} {words:?}");
        assert!(heart.width() > 30.0, "larger: {heart:?}");

        // The add button opens the checklist, for a liked song or not.
        accessible_frame(
            &ctx,
            &mut app,
            vec![accessible_action(add_id, AccessibleAction::Click, None)],
        );
        accessible_frame(&ctx, &mut app, vec![]);
        assert!(egui::Popup::is_any_open(&ctx), "the checklist opens");
        accessible_frame(
            &ctx,
            &mut app,
            vec![keyboard(egui::Key::Escape, egui::Modifiers::NONE)],
        );

        // Over the cover, its arrow docks it large ...
        let cover = egui::pos2(
            (add.right() + words.left()) / 2.0,
            800.0 - app.settings.player_bar_height / 2.0,
        );
        accessible_frame(&ctx, &mut app, vec![egui::Event::PointerMoved(cover)]);
        let tree = accessible_frame(&ctx, &mut app, vec![egui::Event::PointerMoved(cover)]);
        let (up, up_at, _) = labelled_nodes(&tree, "Expand the cover")[0];
        accessible_frame(
            &ctx,
            &mut app,
            vec![accessible_action(up, AccessibleAction::Click, None)],
        );
        assert!(app.settings.art_expanded);
        // ... and in the same spot, pointing down, puts it back.
        let tree = accessible_frame(&ctx, &mut app, vec![egui::Event::PointerMoved(cover)]);
        assert!(labelled_nodes(&tree, "Expand the cover").is_empty());
        let (down, down_at, _) = labelled_nodes(&tree, "Collapse the cover")[0];
        assert_eq!(up_at, down_at);
        accessible_frame(
            &ctx,
            &mut app,
            vec![accessible_action(down, AccessibleAction::Click, None)],
        );
        assert!(!app.settings.art_expanded);
        app.backend.shutdown();
    }

    /// Round 177: the computer's mute tile, always there, stands right of
    /// the volume triangle, before the percent box, and a second click puts
    /// the volume back.
    #[test]
    fn the_mute_tile_stands_right_of_the_triangle() {
        use egui::accesskit::{Action as AccessibleAction, Role};
        let (ctx, mut app) = accessible_app("player-bar-mute-button");
        accessible_frame(&ctx, &mut app, vec![]);
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        let (mute, at, _) = labelled_nodes(&tree, "Mute")[0];
        let triangle = labelled_nodes(&tree, "Volume (%)")[0].1;
        assert!(at.left() >= triangle.right(), "{at:?} right of {triangle:?}");
        let typed = labelled_nodes(&tree, "Type a volume (%)")[0].1;
        assert!(at.right() <= typed.left(), "the percent box past it");
        // At any window width the tile keeps its room: right of the
        // triangle while it stands, a few points before the percent box,
        // and there once the triangle gives way.
        for width in [1920.0, 1280.0, 1100.0, 1000.0, 900.0, 800.0] {
            let mut frame = || {
                let mut output = ctx.run_ui(
                    egui::RawInput {
                        screen_rect: Some(egui::Rect::from_min_size(
                            egui::Pos2::ZERO,
                            egui::vec2(width, 800.0),
                        )),
                        ..Default::default()
                    },
                    |ui| app.frame_ui(ui),
                );
                output.textures_delta.clear();
                output.platform_output.accesskit_update.expect("tree")
            };
            frame();
            let tree = frame();
            let mutes = labelled_nodes(&tree, "Mute");
            assert_eq!(mutes.len(), 1, "{width}: one mute tile");
            let tile = mutes[0].1;
            assert!(tile.right() <= width, "{width}: {tile:?}");
            if let Some((_, triangle, _)) = labelled_nodes(&tree, "Volume (%)").first() {
                assert!(
                    tile.left() >= triangle.right(),
                    "{width}: {tile:?} {triangle:?}"
                );
            }
            if let Some((_, typed, _)) = labelled_nodes(&tree, "Type a volume (%)").first() {
                let gap = typed.left() - tile.right();
                assert!((2.0..=16.0).contains(&gap), "{width}: gap {gap}");
            }
        }
        accessible_frame(&ctx, &mut app, vec![]);
        let before = app.now_playing().unwrap().volume_percent;
        assert!(before > 0);
        accessible_frame(
            &ctx,
            &mut app,
            vec![accessible_action(mute, AccessibleAction::Click, None)],
        );
        accessible_frame(&ctx, &mut app, vec![]);
        assert_eq!(app.now_playing().unwrap().volume_percent, 0);
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        let unmute = accessible_node(&tree, "Unmute", Role::Button);
        assert_eq!(unmute, mute, "the same button");
        accessible_frame(
            &ctx,
            &mut app,
            vec![accessible_action(unmute, AccessibleAction::Click, None)],
        );
        accessible_frame(&ctx, &mut app, vec![]);
        assert_eq!(app.now_playing().unwrap().volume_percent, before);
        app.backend.shutdown();
    }

    /// Round 177: back and forward stand over a page held in pane 2, not
    /// over the Library at the side, which is no page to go back from and
    /// has no room for them; the top bar's are greyed while there is
    /// nowhere to go.
    #[test]
    fn back_and_forward_stand_over_pane_pages_not_the_side_library() {
        let (ctx, mut app) = accessible_app("library-history");
        app.settings.sidebar_visible = true;
        accessible_frame(&ctx, &mut app, vec![]);
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        let sidebar = egui::PanelState::load(&ctx, egui::Id::new("sidebar"))
            .map(|state| state.outer_rect)
            .expect("the sidebar");
        let in_sidebar = |tree: &egui::accesskit::TreeUpdate, label: &str| {
            labelled_nodes(tree, label)
                .into_iter()
                .find(|(_, rect, _)| sidebar.contains_rect(*rect))
        };
        assert!(
            in_sidebar(&tree, "Back").is_none(),
            "no Back over the Library"
        );
        assert!(
            in_sidebar(&tree, "Forward").is_none(),
            "no Forward over the Library"
        );
        // A fresh window's top bar has nowhere to go.
        assert!(
            !labelled_nodes(&tree, "Back").is_empty(),
            "the top bar's Back"
        );
        assert!(
            labelled_nodes(&tree, "Back")
                .iter()
                .all(|(_, _, greyed)| *greyed)
        );

        // A page held in pane 2 has its row, back and forward there too.
        app.actions
            .push(crate::model::Action::OpenInLibraryPane(crate::model::Page::LikedSongs));
        accessible_frame(&ctx, &mut app, vec![]);
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        let (_, back, _) = in_sidebar(&tree, "Back").expect("Back over the page");
        let (_, forward, forward_greyed) =
            in_sidebar(&tree, "Forward").expect("Forward over the page");
        assert!(forward_greyed, "nowhere to go forward to yet");
        assert!(back.right() <= forward.left());
        app.backend.shutdown();
    }

    /// The device list opens beside the button it was opened from: below
    /// the title bar's "Playing on" badge, above the player bar's tile,
    /// wherever the bar's layout puts that.
    #[test]
    fn the_device_list_opens_beside_the_button_that_opened_it() {
        use egui::accesskit::{Action as AccessibleAction, Role};
        let (ctx, mut app) = accessible_app("devices-beside");
        let bounds = |tree: &egui::accesskit::TreeUpdate, id| {
            let node = &tree.nodes.iter().find(|(node, _)| *node == id).unwrap().1;
            let b = node.bounds().unwrap();
            egui::Rect::from_min_max(
                egui::pos2(b.x0 as f32, b.y0 as f32),
                egui::pos2(b.x1 as f32, b.y1 as f32),
            )
        };
        let popup = || {
            egui::AreaState::load(&ctx, egui::Id::new("devices-popup"))
                .expect("the device list is shown")
                .rect()
        };
        let click =
            |app: &mut App,
             find: &dyn Fn(&egui::accesskit::TreeUpdate) -> egui::accesskit::NodeId| {
                accessible_frame(&ctx, app, vec![]);
                let tree = accessible_frame(&ctx, app, vec![]);
                let id = find(&tree);
                let button = bounds(&tree, id);
                accessible_frame(
                    &ctx,
                    app,
                    vec![accessible_action(id, AccessibleAction::Click, None)],
                );
                for _ in 0..3 {
                    accessible_frame(&ctx, app, vec![]);
                }
                button
            };
        let badge = |tree: &egui::accesskit::TreeUpdate| {
            tree.nodes
                .iter()
                .find(|(_, node)| {
                    node.role() == Role::Button
                        && node
                            .label()
                            .is_some_and(|name| name.starts_with("Playing on"))
                })
                .expect("the demo plays on another device")
                .0
        };
        let tile = |tree: &egui::accesskit::TreeUpdate| {
            accessible_node(tree, "Connect to a device", Role::Button)
        };

        let button = click(&mut app, &badge);
        assert!(app.show_devices);
        let shown = popup();
        assert!(shown.top() >= button.bottom(), "{shown:?} under {button:?}");
        assert!(
            shown.top() - button.bottom() <= 24.0,
            "{shown:?} under {button:?}"
        );
        assert!(
            (shown.right() - button.right()).abs() <= 24.0,
            "{shown:?} under {button:?}"
        );
        click(&mut app, &badge);
        assert!(!app.show_devices);

        // The devices tile is in the top bar with the pane tiles, the
        // player bar's gone, and the list hangs from it with room to show
        // more than a row or two.
        accessible_frame(&ctx, &mut app, vec![]);
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        let tiles = tree
            .nodes
            .iter()
            .filter(|(_, node)| {
                node.label() == Some("Connect to a device") && node.role() == Role::Button
            })
            .count();
        assert_eq!(tiles, 1, "one devices button");
        let button = click(&mut app, &tile);
        assert!(app.show_devices);
        assert!(button.bottom() < 80.0, "{button:?} in the top bar");
        let shown = popup();
        assert!(shown.top() >= button.bottom(), "{shown:?} under {button:?}");
        assert!(
            shown.top() - button.bottom() <= 24.0,
            "{shown:?} under {button:?}"
        );
        assert!(
            shown.left() <= button.right() && shown.right() >= button.left(),
            "{shown:?} beside {button:?}"
        );
        assert!(shown.height() > 160.0, "{shown:?} cut short");
        click(&mut app, &tile);
        assert!(!app.show_devices);
        app.backend.shutdown();
    }

    /// The empty space's tooltip belongs to the empty space: once shown, it
    /// closes when the pointer moves onto a control drawn over the bar.
    #[cfg(feature = "demo")]
    #[test]
    fn the_visualizer_tooltip_stays_off_the_player_bar_controls() {
        let (ctx, mut app) = accessible_app("player-bar-tooltip");
        ctx.global_style_mut(|style| style.interaction.tooltip_delay = 0.0);
        let mut time = 0.0;
        let mut draw = |app: &mut App, pos: egui::Pos2| {
            time += 1.0;
            let mut output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(1280.0, 800.0),
                    )),
                    time: Some(time),
                    events: vec![egui::Event::PointerMoved(pos)],
                    ..Default::default()
                },
                |ui| crate::ui::player_bar::show(app, ui),
            );
            output.textures_delta.clear();
            fn texts(shape: &egui::epaint::Shape, found: &mut Vec<String>) {
                match shape {
                    egui::epaint::Shape::Text(text) => found.push(text.galley.job.text.clone()),
                    egui::epaint::Shape::Vec(shapes) => {
                        shapes.iter().for_each(|shape| texts(shape, found));
                    }
                    _ => {}
                }
            }
            let mut found = Vec::new();
            output
                .shapes
                .iter()
                .for_each(|clipped| texts(&clipped.shape, &mut found));
            found
        };
        let tip = "Click to change the visualizer";

        // #given the tooltip shown over the empty margin beside the cover
        let empty = egui::pos2(6.0, 796.0);
        for _ in 0..3 {
            draw(&mut app, empty);
        }
        assert!(draw(&mut app, empty).iter().any(|text| text == tip));

        // #when the pointer moves onto the play button
        let play = egui::pos2(127.0, 800.0 - crate::settings::PLAYER_BAR_HEIGHTS.0 / 2.0);
        for _ in 0..3 {
            draw(&mut app, play);
        }

        // #then the tooltip is gone
        let shown = draw(&mut app, play);
        assert!(!shown.iter().any(|text| text == tip), "{shown:?}");
        app.backend.shutdown();
    }

    #[test]
    fn loading_collections_keep_their_hero_layout() {
        fn playlist(app: &mut App, ui: &mut egui::Ui) {
            crate::ui::collection::playlist(app, ui, "pl1");
        }
        fn album(app: &mut App, ui: &mut egui::Ui) {
            crate::ui::collection::album(app, ui, "alb0");
        }
        fn artist(app: &mut App, ui: &mut egui::Ui) {
            crate::ui::artist::show(app, ui, "art0");
        }
        fn show(app: &mut App, ui: &mut egui::Ui) {
            crate::ui::show::show(app, ui, "sh0");
        }

        let (ctx, mut app) = accessible_app("loading-collections");
        app.playlist_pages.remove("pl1");
        app.album_pages.remove("alb0");
        app.artist_pages.remove("art0");
        app.show_pages.remove("sh0");
        app.library.playlists = Loadable::Loaded(Vec::new());
        app.library.albums.items.clear();
        app.library.artists.items.clear();
        app.library.shows.items.clear();
        app.search.results.get_mut().unwrap().albums = None;
        for (title, detail, view) in [
            (
                "Late night focus",
                "Carmine",
                playlist as fn(&mut App, &mut egui::Ui),
            ),
            ("Fragments", "Bonobo", album),
            ("Bonobo", "electronic, downtempo, ambient", artist),
            ("Rework", "37signals", show),
        ] {
            let painted = view_frame(&ctx, &mut app, vec![], view);
            let title = painted.iter().find(|(text, _)| text == title).unwrap().1;
            assert!(painted.iter().any(|(text, _)| text.contains(detail)));
            // The songs to come are skeleton rows, which screen readers
            // hear as Loading…, below the known header (#674).
            let mut output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(1280.0, 2200.0),
                    )),
                    ..Default::default()
                },
                |ui| view(&mut app, ui),
            );
            output.textures_delta.clear();
            let tree = output.platform_output.accesskit_update.unwrap();
            let loading = tree
                .nodes
                .iter()
                .find(|(_, node)| {
                    node.label() == Some("Loading…") || node.value() == Some("Loading…")
                })
                .and_then(|(_, node)| node.bounds())
                .expect("a loading skeleton");
            assert!(loading.y0 as f32 > title.bottom());
            assert!(
                !painted.iter().any(|(text, _)| text == "Loading…"),
                "no spinner row"
            );
        }
        app.backend.shutdown();
    }

    /// Home's shelves wait in card-shaped skeletons, not a spinner row, each
    /// heard as Loading… (#674).
    #[test]
    fn loading_home_shelves_show_card_skeletons() {
        let (ctx, mut app) = accessible_app("loading-home");
        app.home.recently_played = Loadable::Loading;
        app.home.top_artists = Loadable::Loading;
        app.home.made_for_you = Loadable::Loading;
        let view = crate::ui::home::show;
        view_frame(&ctx, &mut app, vec![], view);
        let painted = view_frame(&ctx, &mut app, vec![], view);
        assert!(!painted.iter().any(|(text, _)| text == "Loading…"));
        let mut output = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(1280.0, 2200.0),
                )),
                ..Default::default()
            },
            |ui| view(&mut app, ui),
        );
        output.textures_delta.clear();
        let tree = output.platform_output.accesskit_update.unwrap();
        let skeletons = tree
            .nodes
            .iter()
            .filter(|(_, node)| {
                node.value() == Some("Loading…") || node.label() == Some("Loading…")
            })
            .count();
        assert_eq!(skeletons, 3, "one per loading shelf");
        app.backend.shutdown();
    }

    #[test]
    fn failed_collections_keep_known_metadata_above_retry() {
        fn playlist(app: &mut App, ui: &mut egui::Ui) {
            crate::ui::collection::playlist(app, ui, "pl1");
        }
        fn album(app: &mut App, ui: &mut egui::Ui) {
            crate::ui::collection::album(app, ui, "alb0");
        }
        fn artist(app: &mut App, ui: &mut egui::Ui) {
            crate::ui::artist::show(app, ui, "art0");
        }
        fn show(app: &mut App, ui: &mut egui::Ui) {
            crate::ui::show::show(app, ui, "sh0");
        }

        let (ctx, mut app) = accessible_app("failed-collections");
        app.playlist_pages.get_mut("pl1").unwrap().playlist =
            Loadable::Failed("Connection interrupted".into());
        app.album_pages.get_mut("alb0").unwrap().album =
            Loadable::Failed("Connection interrupted".into());
        app.artist_pages.get_mut("art0").unwrap().artist =
            Loadable::Failed("Connection interrupted".into());
        app.show_pages.get_mut("sh0").unwrap().show =
            Loadable::Failed("Connection interrupted".into());

        for (title, detail, view) in [
            (
                "Late night focus",
                "Carmine",
                playlist as fn(&mut App, &mut egui::Ui),
            ),
            ("Fragments", "Bonobo", album),
            ("Bonobo", "electronic, downtempo, ambient", artist),
            ("Rework", "37signals", show),
        ] {
            let painted = view_frame(&ctx, &mut app, vec![], view);
            let title = painted.iter().find(|(text, _)| text == title).unwrap().1;
            assert!(painted.iter().any(|(text, _)| text.contains(detail)));
            assert!(
                painted
                    .iter()
                    .any(|(text, _)| text == "Connection interrupted")
            );
            let retry = painted.iter().find(|(text, _)| text == "Retry").unwrap().1;
            assert!(retry.top() > title.bottom());
        }
        app.backend.shutdown();
    }

    fn pointer_click(pos: egui::Pos2, button: egui::PointerButton) -> Vec<egui::Event> {
        vec![
            egui::Event::PointerMoved(pos),
            egui::Event::PointerButton {
                pos,
                button,
                pressed: true,
                modifiers: egui::Modifiers::NONE,
            },
            egui::Event::PointerButton {
                pos,
                button,
                pressed: false,
                modifiers: egui::Modifiers::NONE,
            },
        ]
    }

    /// Painted labels of a freshly drawn menu, for asserting which entries
    /// a context offers.
    fn menu_text(output: &egui::FullOutput) -> Vec<(String, egui::Rect)> {
        fn walk(shape: &egui::epaint::Shape, text: &mut Vec<(String, egui::Rect)>) {
            match shape {
                egui::epaint::Shape::Text(shape) => text.push((
                    shape.galley.job.text.clone(),
                    shape.galley.rect.translate(shape.pos.to_vec2()),
                )),
                egui::epaint::Shape::Vec(shapes) => {
                    shapes.iter().for_each(|shape| walk(shape, text));
                }
                _ => {}
            }
        }
        let mut text = Vec::new();
        for shape in &output.shapes {
            walk(&shape.shape, &mut text);
        }
        text
    }

    #[test]
    fn choosing_a_language_redraws_the_interface_at_once_and_is_saved() {
        use crate::i18n::{Locale, gettext};
        use crate::settings::LanguageChoice;
        use egui::accesskit::Role;
        let (ctx, mut app) = accessible_app("language-picker");
        // The Settings category with the rows this looks at.
        app.settings_category = crate::model::SettingsCategory::Look;
        app.open(Page::Settings);
        ctx.data_mut(|data| {
            data.insert_temp(egui::Id::new("settings-filter"), "Language".to_string())
        });
        assert_eq!(app.settings.language, LanguageChoice::System);
        for _ in 0..3 {
            view_frame(&ctx, &mut app, vec![], App::frame_ui);
        }
        let painted = view_frame(&ctx, &mut app, vec![], App::frame_ui);
        // The language picker's System, not the System category in the list.
        let picker = painted
            .iter()
            .filter(|(text, _)| text == "System")
            .max_by(|a, b| a.1.center().x.total_cmp(&b.1.center().x))
            .unwrap()
            .1
            .center();
        view_frame(
            &ctx,
            &mut app,
            pointer_click(picker, egui::PointerButton::Primary),
            App::frame_ui,
        );
        let painted = view_frame(&ctx, &mut app, vec![], App::frame_ui);
        // The menu, drawn last over the page.
        let menu = &painted[painted
            .iter()
            .rposition(|(text, _)| text == "System")
            .unwrap()..];
        let menu_y = |name: &str| {
            menu.iter()
                .filter(|(text, rect)| text == name && rect.center().y > picker.y)
                .map(|(_, rect)| rect.center().y)
                .next()
        };
        // System first, then each language under its own name. The menu
        // scrolls, so only the entries above its fold are painted.
        let mut previous = menu_y("System").expect("System heads the menu");
        let shown = crate::i18n::LOCALES
            .iter()
            .map_while(|locale| menu_y(locale.native_name()))
            .inspect(|&y| {
                assert!(previous < y, "languages are listed in order");
                previous = y;
            })
            .count();
        assert!(shown >= 8, "only {shown} languages fit before scrolling");
        view_frame(
            &ctx,
            &mut app,
            pointer_click(
                sidebar_text(&painted, "Español").center(),
                egui::PointerButton::Primary,
            ),
            App::frame_ui,
        );
        assert_eq!(
            app.settings.language,
            LanguageChoice::Locale(Locale::Spanish)
        );
        assert_eq!(app.locale, Locale::Spanish);
        // The English search text no longer matches the Spanish row.
        crate::ui::settings::clear_search(&ctx);
        accessible_frame(&ctx, &mut app, vec![]);
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        accessible_node(&tree, &gettext(Locale::Spanish, "Back"), Role::Button);
        let id = accessible_node(&tree, &gettext(Locale::Spanish, "Language"), Role::ComboBox);
        let node = &tree
            .nodes
            .iter()
            .find(|(node_id, _)| *node_id == id)
            .unwrap()
            .1;
        assert_eq!(node.value(), Some("Español"));

        app.apply(Action::SetLanguage(LanguageChoice::System), &ctx);
        assert_eq!(app.settings.language, LanguageChoice::System);
        assert_eq!(app.locale, Locale::English, "tests read an English system");
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        accessible_node(&tree, "Back", Role::Button);
        app.backend.shutdown();
    }

    /// Beside the themes folder, a button opens the guide to writing a
    /// theme.
    #[test]
    fn the_theme_row_links_to_the_guide_to_making_a_theme() {
        // Only the page is drawn, so the click's action is collected and
        // never opens a browser.
        let (ctx, mut app) = accessible_app("theme-guide");
        ctx.data_mut(|data| {
            data.insert_temp(egui::Id::new("settings-filter"), "Appearance".to_string())
        });
        for _ in 0..3 {
            view_frame(&ctx, &mut app, vec![], crate::ui::settings::show);
        }
        let painted = view_frame(&ctx, &mut app, vec![], crate::ui::settings::show);
        let guide = sidebar_text(&painted, "How to make a theme").center();
        let folder = sidebar_text(&painted, "Open themes folder").center();
        assert!((guide.y - folder.y).abs() < 1.0, "side by side");
        app.actions.clear();
        view_frame(
            &ctx,
            &mut app,
            pointer_click(guide, egui::PointerButton::Primary),
            crate::ui::settings::show,
        );
        assert!(app.actions.iter().any(|action| matches!(action,
            Action::OpenUrl(url) if url == "https://spotifast.rocks/settings-and-files/#custom-themes")));
        app.backend.shutdown();
    }

    #[test]
    fn custom_theme_picker_applies_the_clicked_palette_and_exposes_its_name_and_value() {
        let (ctx, mut app) = accessible_app("custom-theme-picker");
        // The Settings category with the rows this looks at.
        app.settings_category = crate::model::SettingsCategory::Look;
        app.open(Page::Settings);
        ctx.data_mut(|data| {
            data.insert_temp(egui::Id::new("settings-filter"), "Appearance".to_string())
        });
        let mut palette = crate::theme::Palette::light();
        palette.accent = egui::Color32::from_rgb(140, 63, 165);
        app.custom_themes = crate::theme::Catalog::preview(
            vec![crate::theme::CustomTheme {
                filename: "local.json".into(),
                palette,
            }],
            false,
        );
        for _ in 0..3 {
            view_frame(&ctx, &mut app, vec![], App::frame_ui);
        }
        let painted = view_frame(&ctx, &mut app, vec![], App::frame_ui);
        let picker = sidebar_text(&painted, "Follow system").center();
        view_frame(
            &ctx,
            &mut app,
            pointer_click(picker, egui::PointerButton::Primary),
            App::frame_ui,
        );
        let painted = view_frame(&ctx, &mut app, vec![], App::frame_ui);
        // The menu is drawn last, over the page, whose own Light and Dark
        // choices are below the picker too.
        let menu = &painted[painted
            .iter()
            .rposition(|(text, _)| text == "Follow system")
            .unwrap()..];
        let menu_y = |name: &str| {
            menu.iter()
                .filter(|(text, rect)| text == name && rect.center().y > picker.y)
                .map(|(_, rect)| rect.center().y)
                .next()
                .expect("theme menu entry")
        };
        assert!(menu_y("Follow system") < menu_y("Light"));
        assert!(menu_y("Light") < menu_y("Dark"));
        // Listed by name, without `.json`.
        assert!(menu_y("Dark") < menu_y("local"));
        let custom = sidebar_text(&painted, "local").center();
        view_frame(
            &ctx,
            &mut app,
            pointer_click(custom, egui::PointerButton::Primary),
            App::frame_ui,
        );
        assert_eq!(app.settings.custom_theme.as_deref(), Some("local.json"));
        assert_eq!(app.palette, palette);
        assert_eq!(
            app.settings.custom_theme_cache.as_ref().unwrap().palette,
            palette
        );
        assert_eq!(ctx.theme(), egui::Theme::Light);
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        let id = accessible_node(&tree, "Theme", egui::accesskit::Role::ComboBox);
        let node = &tree
            .nodes
            .iter()
            .find(|(node_id, _)| *node_id == id)
            .unwrap()
            .1;
        assert_eq!(node.value(), Some("local"), "read out as shown");
        app.backend.shutdown();
    }

    /// A setting another one leaves with nothing to do shows greyed out,
    /// saying which, and takes no clicks until that one is on.
    #[test]
    fn a_setting_that_needs_another_is_greyed_out_and_says_which() {
        let (ctx, mut app) = accessible_app("settings-needs");
        app.backend.shutdown();
        app.settings.library_sync = false;
        ctx.data_mut(|data| {
            data.insert_temp(
                egui::Id::new("settings-filter"),
                "When both changed".to_string(),
            )
        });
        for _ in 0..3 {
            view_frame(&ctx, &mut app, vec![], crate::ui::settings::show);
        }
        let painted = view_frame(&ctx, &mut app, vec![], crate::ui::settings::show);
        assert!(
            painted
                .iter()
                .any(|(text, _)| text.ends_with("Needs Keep in step with Spotify.")),
            "it says what it needs"
        );
        let mine = sidebar_text(&painted, "Mine").center();
        let before = app.settings.library_conflicts;
        view_frame(
            &ctx,
            &mut app,
            pointer_click(mine, egui::PointerButton::Primary),
            crate::ui::settings::show,
        );
        assert_eq!(
            app.settings.library_conflicts, before,
            "greyed out, it takes no click"
        );
        app.settings.library_sync = true;
        let painted = view_frame(&ctx, &mut app, vec![], crate::ui::settings::show);
        assert!(
            !painted
                .iter()
                .any(|(text, _)| text.contains("Needs Keep in step with Spotify.")),
            "kept in step, it applies"
        );
    }

    /// While a playback change waits, Apply and restart playback stays at
    /// the foot of the view, though its own row is further down the page.
    #[test]
    fn a_waiting_playback_change_keeps_apply_in_view() {
        let (ctx, mut app) = accessible_app("settings-apply-stuck");
        app.backend.shutdown();
        let size = egui::vec2(1280.0, 700.0);
        app.open(Page::Settings);
        let apply = |painted: &[(String, egui::Rect)]| {
            painted
                .iter()
                .filter(|(text, _)| text == "Apply and restart playback")
                .map(|(_, rect)| *rect)
                .collect::<Vec<_>>()
        };
        let painted = view_frame_sized(&ctx, &mut app, vec![], App::frame_ui, size);
        assert!(apply(&painted).is_empty(), "nothing waits");
        ctx.data_mut(|data| data.insert_temp(egui::Id::new("playback-settings-dirty"), true));
        view_frame_sized(&ctx, &mut app, vec![], App::frame_ui, size);
        let painted = view_frame_sized(&ctx, &mut app, vec![], App::frame_ui, size);
        // At the page's top, Apply's own row is far below the view, which
        // draws nothing out of sight: what shows is the copy kept in view.
        assert!(app.page_scroll.as_ref().is_none_or(|(_, at)| *at < 1.0));
        let shown = apply(&painted);
        assert!(
            !shown.is_empty() && shown.iter().all(|rect| rect.bottom() <= size.y),
            "Apply is in view: {shown:?}"
        );
    }

    /// Settings shows one category at a time, chosen from the list beside
    /// it; a search looks through all of them, each match under its
    /// category's name; and the list stays in view as the page scrolls.
    #[test]
    fn settings_show_one_category_at_a_time() {
        use crate::model::SettingsCategory;
        let (ctx, mut app) = accessible_app("settings-categories");
        app.backend.shutdown();
        // Tall enough for Listening's second section, Playback, under pane
        // 1's row and Account.
        let size = egui::vec2(1280.0, 900.0);
        let frame = |ctx: &egui::Context, app: &mut App, events: Vec<egui::Event>| {
            view_frame_sized(ctx, app, events, App::frame_ui, size)
        };
        let shows = |painted: &[(String, egui::Rect)], text: &str| {
            painted.iter().any(|(shown, _)| shown == text)
        };
        app.open(Page::Settings);
        frame(&ctx, &mut app, vec![]);
        let painted = frame(&ctx, &mut app, vec![]);
        for name in [
            "Listening",
            "Library & Home",
            "Search",
            "Look & feel",
            "Privacy",
            "System",
        ] {
            assert!(shows(&painted, name), "{name} is listed");
        }
        assert!(shows(&painted, "Account") && shows(&painted, "Playback"));
        assert!(!shows(&painted, "Appearance"), "one category at a time");

        let look = sidebar_text(&painted, "Look & feel").center();
        frame(
            &ctx,
            &mut app,
            pointer_click(look, egui::PointerButton::Primary),
        );
        frame(&ctx, &mut app, vec![]);
        let painted = frame(&ctx, &mut app, vec![]);
        assert_eq!(app.settings_category, SettingsCategory::Look);
        assert!(shows(&painted, "Appearance") && !shows(&painted, "Account"));

        // Scrolled down, the list is still at the top of the view.
        let wheel = vec![
            egui::Event::PointerMoved(egui::pos2(900.0, 500.0)),
            egui::Event::MouseWheel {
                unit: egui::MouseWheelUnit::Point,
                delta: egui::vec2(0.0, -2000.0),
                modifiers: egui::Modifiers::NONE,
                phase: egui::TouchPhase::Move,
            },
        ];
        frame(&ctx, &mut app, wheel);
        let mut painted = Vec::new();
        for _ in 0..30 {
            painted = frame(&ctx, &mut app, vec![]);
        }
        assert!(app.page_scroll.as_ref().is_some_and(|(_, at)| *at > 500.0));
        assert!(
            painted
                .iter()
                .any(|(text, rect)| text == "Listening" && rect.top() < 200.0),
            "the list stays in view"
        );

        // A search looks through every category.
        ctx.data_mut(|data| {
            data.insert_temp(egui::Id::new("settings-filter"), "Tray icon".to_string())
        });
        frame(&ctx, &mut app, vec![]);
        let painted = frame(&ctx, &mut app, vec![]);
        assert!(shows(&painted, "Window and system"), "found in System");
        assert!(
            painted.iter().filter(|(text, _)| text == "System").count() >= 2,
            "under its category's name, beside the list's"
        );
    }

    /// Settings offers Off, the window and the tray for a start at login,
    /// and a pick is an action; a run that cannot register shows no row.
    #[test]
    fn start_with_computer_offers_three_choices_and_asks_for_the_pick() {
        use fastframe_autostart::{Start, State};
        let (ctx, mut app) = accessible_app("start-with-computer");
        app.backend.shutdown();
        ctx.data_mut(|data| {
            data.insert_temp(egui::Id::new("settings-filter"), "Start with".to_string())
        });
        for _ in 0..3 {
            view_frame(&ctx, &mut app, vec![], crate::ui::settings::show);
        }
        let painted = view_frame(&ctx, &mut app, vec![], crate::ui::settings::show);
        sidebar_text(&painted, "Start with your computer");
        sidebar_text(&painted, "Off");
        sidebar_text(&painted, "With the window");
        let (in_tray, starting_in_tray) = if cfg!(target_os = "macos") {
            ("In the menu bar", "Starting in the menu bar")
        } else {
            ("In the tray", "Starting in the tray")
        };
        let tray = sidebar_text(&painted, in_tray).center();
        view_frame(
            &ctx,
            &mut app,
            pointer_click(tray, egui::PointerButton::Primary),
            crate::ui::settings::show,
        );
        assert!(matches!(
            app.actions.as_slice(),
            [Action::SetStartWithComputer(Some(Start::Hidden))]
        ));
        app.actions.clear();

        // Off keeps the tray out of reach: the row says the window opens.
        app.autostart = Some(State::On(Start::Hidden));
        app.settings.keep_playing_in_background = false;
        let painted = view_frame(&ctx, &mut app, vec![], crate::ui::settings::show);
        assert!(painted.iter().any(|(text, _)| {
            text.starts_with(&format!(
                "{starting_in_tray} needs Keep music playing when the window closes."
            ))
        }));

        app.autostart = Some(State::Unsupported);
        let painted = view_frame(&ctx, &mut app, vec![], crate::ui::settings::show);
        assert!(
            !painted.iter().any(|(text, _)| text == in_tray),
            "nothing to offer where nothing can be registered"
        );
    }

    /// Follow system offers a light and a dark theme, each listing only the
    /// palettes of its base; a fixed choice hides them (#619).
    #[test]
    fn follow_system_offers_a_light_and_a_dark_theme_of_their_own_base() {
        let (ctx, mut app) = accessible_app("theme-pair-picker");
        app.backend.shutdown();
        app.open(Page::Settings);
        ctx.data_mut(|data| {
            data.insert_temp(egui::Id::new("settings-filter"), "Appearance".to_string())
        });
        let theme = |filename: &str, palette| crate::theme::CustomTheme {
            filename: filename.into(),
            palette,
        };
        app.custom_themes = crate::theme::Catalog::preview(
            vec![
                theme("Latte.json", crate::theme::Palette::light()),
                theme("Mocha.json", crate::theme::Palette::dark()),
            ],
            false,
        );
        for _ in 0..3 {
            view_frame(&ctx, &mut app, vec![], App::frame_ui);
        }
        let painted = view_frame(&ctx, &mut app, vec![], App::frame_ui);
        let title = sidebar_text(&painted, "Light mode theme");
        assert!(sidebar_text(&painted, "Dark mode theme").top() > title.top());
        // The picker beside the title shows Spotifast's own Light.
        let picker = painted
            .iter()
            .find(|(text, rect)| {
                text == "Light" && (rect.center().y - title.center().y).abs() < 30.0
            })
            .map(|(_, rect)| rect.center())
            .expect("light mode picker");
        view_frame(
            &ctx,
            &mut app,
            pointer_click(picker, egui::PointerButton::Primary),
            App::frame_ui,
        );
        let painted = view_frame(&ctx, &mut app, vec![], App::frame_ui);
        assert!(
            painted.iter().all(|(text, _)| text != "Mocha"),
            "a dark palette is not offered for light mode"
        );
        let latte = sidebar_text(&painted, "Latte").center();
        view_frame(
            &ctx,
            &mut app,
            pointer_click(latte, egui::PointerButton::Primary),
            App::frame_ui,
        );
        assert_eq!(
            app.settings
                .theme_pair
                .filename(fastframe_theme::Base::Light),
            Some("Latte.json")
        );
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        let id = accessible_node(&tree, "Light mode theme", egui::accesskit::Role::ComboBox);
        let node = &tree
            .nodes
            .iter()
            .find(|(node_id, _)| *node_id == id)
            .unwrap()
            .1;
        assert_eq!(node.value(), Some("Latte"), "read out as shown");

        app.apply(Action::SetTheme(crate::settings::ThemeChoice::Dark), &ctx);
        let painted = view_frame(&ctx, &mut app, vec![], App::frame_ui);
        assert!(
            painted
                .iter()
                .any(|(text, _)| text.ends_with("Needs Theme set to Follow system.")),
            "a fixed theme greys out the light and dark themes, saying why"
        );
    }

    #[test]
    fn themes_folder_button_is_visible_accessible_and_emits_an_action() {
        let (ctx, mut app) = accessible_app("themes-folder-button");
        app.backend.shutdown();
        ctx.data_mut(|data| {
            data.insert_temp(egui::Id::new("settings-filter"), "Theme".to_string())
        });
        for _ in 0..3 {
            view_frame(&ctx, &mut app, vec![], crate::ui::settings::show);
        }
        let painted = view_frame(&ctx, &mut app, vec![], crate::ui::settings::show);
        let button = sidebar_text(&painted, "Open themes folder").center();
        view_frame(
            &ctx,
            &mut app,
            pointer_click(button, egui::PointerButton::Primary),
            crate::ui::settings::show,
        );
        assert!(matches!(app.actions.as_slice(), [Action::OpenThemesFolder]));
        app.actions.clear();
        app.open(Page::Settings);
        ctx.data_mut(|data| {
            data.insert_temp(egui::Id::new("settings-filter"), "Theme".to_string())
        });
        accessible_frame(&ctx, &mut app, vec![]);
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        accessible_node(&tree, "Open themes folder", egui::accesskit::Role::Button);
        assert!(
            !app.dirs.config.join("themes").exists(),
            "drawing cannot open or create folders"
        );
    }

    /// The painted rect of a sidebar label, for pointer tests against the
    /// sidebar's private rows.
    fn sidebar_text(painted: &[(String, egui::Rect)], label: &str) -> egui::Rect {
        painted
            .iter()
            .find(|(text, _)| text == label)
            .map(|(_, rect)| *rect)
            .unwrap_or_else(|| panic!("missing sidebar text {label:?}"))
    }

    fn double_click(pos: egui::Pos2) -> [Vec<egui::Event>; 2] {
        [
            pointer_click(pos, egui::PointerButton::Primary),
            pointer_click(pos, egui::PointerButton::Primary),
        ]
    }

    fn played_contexts(app: &App) -> Vec<String> {
        app.actions
            .iter()
            .filter_map(|action| match action {
                Action::PlayContext { uri, .. } => Some(uri.clone()),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn search_top_result_opens_the_menu_for_its_item() {
        for kind in ["track", "artist", "album", "playlist", "show"] {
            let (ctx, mut app) = accessible_app(&format!("top-result-{kind}"));
            let (results, title, uri) = match kind {
                "track" => {
                    let item = track(0);
                    (
                        SearchResults {
                            tracks: Some(page(vec![item.clone()])),
                            ..Default::default()
                        },
                        item.name,
                        item.uri,
                    )
                }
                "artist" => {
                    let item = artist(0);
                    (
                        SearchResults {
                            artists: Some(page(vec![item.clone()])),
                            ..Default::default()
                        },
                        item.name,
                        item.uri,
                    )
                }
                "album" => {
                    let item = album(0);
                    (
                        SearchResults {
                            albums: Some(page(vec![item.clone()])),
                            ..Default::default()
                        },
                        item.name,
                        item.uri,
                    )
                }
                "playlist" => {
                    let item = playlist(0);
                    (
                        SearchResults {
                            playlists: Some(page(vec![item.clone()])),
                            ..Default::default()
                        },
                        item.name,
                        item.uri,
                    )
                }
                _ => {
                    let item = show(0);
                    (
                        SearchResults {
                            shows: Some(page(vec![item.clone()])),
                            ..Default::default()
                        },
                        item.name,
                        item.uri,
                    )
                }
            };
            app.search.results = Loadable::Loaded(results);
            app.saved.clear();
            search_frame(&ctx, &mut app, vec![]);
            let text = search_frame(&ctx, &mut app, vec![]);
            let pos = text
                .iter()
                .find(|(text, _)| text == &title)
                .expect("top result title")
                .1
                .center();
            app.actions.clear();
            search_frame(
                &ctx,
                &mut app,
                pointer_click(pos, egui::PointerButton::Secondary),
            );
            let text = search_frame(&ctx, &mut app, vec![]);
            assert!(
                app.actions.is_empty(),
                "right-clicking {kind} must not navigate or play"
            );
            let expected = match kind {
                "track" => &[
                    "Add to queue",
                    "Save to Liked Songs",
                    "Add to playlist",
                    "Go to song radio",
                    "Go to artist",
                    "Go to album",
                ][..],
                "artist" => &["Play", "Follow"][..],
                "album" => &[
                    "Play",
                    "Shuffle play",
                    "Add to queue",
                    "Add to playlist",
                    "Add to Your Library",
                ][..],
                _ => &["Play", "Add to Your Library"][..],
            };
            for label in expected {
                assert!(
                    text.iter().any(|(text, _)| text == label),
                    "{kind} menu is missing {label}"
                );
            }
            let copy = text
                .iter()
                .find(|(text, _)| text == "Copy link")
                .unwrap_or_else(|| {
                    panic!("right-clicking the {kind} top result must open its menu")
                });
            search_frame(
                &ctx,
                &mut app,
                pointer_click(copy.1.center(), egui::PointerButton::Primary),
            );
            assert!(
                matches!(app.actions.as_slice(), [crate::model::Action::CopyLink(link)] if link == &uri)
            );
            app.backend.shutdown();
        }
    }

    #[test]
    fn song_menu_copies_the_title_and_artists_from_a_submenu() {
        let (ctx, mut app) = accessible_app("song-menu-copy-details");
        let mut item = track(0);
        item.artists = vec![
            ArtistRef {
                id: Some("first".into()),
                name: "Ween".into(),
                uri: Some("spotify:artist:first".into()),
            },
            ArtistRef {
                id: None,
                name: "Guest".into(),
                uri: None,
            },
        ];
        let title = item.name.clone();
        app.search.results = Loadable::Loaded(SearchResults {
            tracks: Some(page(vec![item])),
            ..Default::default()
        });
        for (label, expected) in [
            ("Song title", title.clone()),
            ("Artist", "Ween, Guest".to_string()),
            ("Artist and song title", format!("Ween, Guest - {title}")),
        ] {
            search_frame(&ctx, &mut app, vec![]);
            let text = search_frame(&ctx, &mut app, vec![]);
            let pos = text
                .iter()
                .find(|(text, _)| text == &title)
                .expect("top result title")
                .1
                .center();
            search_frame(
                &ctx,
                &mut app,
                pointer_click(pos, egui::PointerButton::Secondary),
            );
            let text = search_frame(&ctx, &mut app, vec![]);
            assert!(
                !text.iter().any(|(text, _)| text == "Song title"),
                "the copy entries stay inside the submenu"
            );
            let details = text
                .iter()
                .find(|(text, _)| text == "Copy details")
                .expect("the song menu offers Copy details")
                .1
                .center();
            search_frame(
                &ctx,
                &mut app,
                pointer_click(details, egui::PointerButton::Primary),
            );
            search_frame(&ctx, &mut app, vec![]);
            let mut output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(1280.0, 2200.0),
                    )),
                    ..Default::default()
                },
                |ui| crate::ui::search::show(&mut app, ui),
            );
            output.textures_delta.clear();
            let text = menu_text(&output);
            let tree = output.platform_output.accesskit_update.unwrap();
            // A menu item spans its menu, so its width is the menu's.
            let width = tree
                .nodes
                .iter()
                .find(|(_, node)| {
                    node.role() == egui::accesskit::Role::Button
                        && node.label() == Some("Song title")
                })
                .and_then(|(_, node)| node.bounds())
                .expect("the submenu's first entry")
                .width();
            assert!(width <= 300.0, "the submenu is {width} points wide");
            let entry = text
                .iter()
                .rev()
                .find(|(text, _)| text == label)
                .unwrap_or_else(|| panic!("Copy details is missing {label}"))
                .1
                .center();
            app.actions.clear();
            search_frame(
                &ctx,
                &mut app,
                pointer_click(entry, egui::PointerButton::Primary),
            );
            assert!(
                matches!(app.actions.as_slice(), [Action::CopyText(text)] if text == &expected),
                "{label}: {:?}",
                app.actions
            );
        }
        app.backend.shutdown();
    }

    /// A local file's title comes from its URI and can be empty, so each
    /// entry needs only what it copies.
    #[test]
    fn copy_details_offers_only_what_the_song_has() {
        for (case, title, artist, offered) in [
            ("no-title", "", "Ween", &["Artist"][..]),
            ("no-artist", "Mutilated Lips", "", &["Song title"][..]),
            ("neither", "", "", &[][..]),
        ] {
            let (ctx, mut app) = accessible_app(&format!("song-menu-copy-{case}"));
            let mut song = track(0);
            song.name = title.into();
            song.artists = (!artist.is_empty())
                .then(|| ArtistRef {
                    name: artist.into(),
                    ..Default::default()
                })
                .into_iter()
                .collect();
            let song = PlayableItem::Track(song);
            let draw = |app: &mut App, events| {
                let mut output = ctx.run_ui(
                    egui::RawInput {
                        screen_rect: Some(egui::Rect::from_min_size(
                            egui::Pos2::ZERO,
                            egui::vec2(1280.0, 800.0),
                        )),
                        events,
                        ..Default::default()
                    },
                    |ui| crate::ui::widgets::item_menu(ui, app, &song, None, None),
                );
                output.textures_delta.clear();
                menu_text(&output)
            };
            draw(&mut app, vec![]);
            let text = draw(&mut app, vec![]);
            let details = text.iter().find(|(text, _)| text == "Copy details");
            let Some((_, details)) = details else {
                assert!(offered.is_empty(), "{case}: Copy details is missing");
                app.backend.shutdown();
                continue;
            };
            assert!(
                !offered.is_empty(),
                "{case}: Copy details has nothing to copy"
            );
            draw(
                &mut app,
                pointer_click(details.center(), egui::PointerButton::Primary),
            );
            draw(&mut app, vec![]);
            let text = draw(&mut app, vec![]);
            for label in ["Song title", "Artist", "Artist and song title"] {
                assert_eq!(
                    text.iter().any(|(text, _)| text == label),
                    offered.contains(&label),
                    "{case}: {label}"
                );
            }
            let entry = text
                .iter()
                .find(|(text, _)| text == offered[0])
                .expect("the submenu's entry")
                .1
                .center();
            app.actions.clear();
            draw(&mut app, pointer_click(entry, egui::PointerButton::Primary));
            let expected = if title.is_empty() { artist } else { title };
            assert!(
                matches!(app.actions.as_slice(), [Action::CopyText(text)] if text == expected),
                "{case}: {:?}",
                app.actions
            );
            app.backend.shutdown();
        }
    }

    #[test]
    fn song_top_result_artist_name_opens_the_available_profile_or_the_album() {
        for artist_id in [Some("ween"), None] {
            let (ctx, mut app) = accessible_app("top-result-song-artist");
            let mut item = track(0);
            let album_id = item.album.as_ref().unwrap().id.clone();
            item.artists = vec![ArtistRef {
                id: artist_id.map(str::to_string),
                name: "Ween".into(),
                uri: artist_id.map(|id| format!("spotify:artist:{id}")),
            }];
            app.search.results = Loadable::Loaded(SearchResults {
                tracks: Some(page(vec![item])),
                ..Default::default()
            });
            search_frame(&ctx, &mut app, vec![]);
            let text = search_frame(&ctx, &mut app, vec![]);
            let songs_left = text
                .iter()
                .filter(|(text, _)| text == "Songs")
                .max_by(|(_, left), (_, right)| left.left().total_cmp(&right.left()))
                .expect("songs heading")
                .1
                .left();
            let artist = text
                .iter()
                .find(|(text, rect)| text == "Ween" && rect.left() < songs_left)
                .expect("top result artist name");
            app.actions.clear();
            search_frame(
                &ctx,
                &mut app,
                pointer_click(
                    egui::pos2(artist.1.right() - 4.0, artist.1.center().y),
                    egui::PointerButton::Primary,
                ),
            );
            if artist_id.is_some() {
                assert!(
                    matches!(app.actions.as_slice(), [Action::Open(Page::Artist(id))] if id == "ween")
                );
            } else {
                assert!(
                    matches!(app.actions.as_slice(), [Action::Open(Page::Album(id))] if id == &album_id)
                );
            }
            app.backend.shutdown();
        }
    }

    fn check_card_menu(
        app: &mut App,
        ctx: &egui::Context,
        view: fn(&mut App, &mut egui::Ui),
        section: &str,
        title: &str,
        uri: &str,
        labels: &[&str],
    ) {
        view_frame(ctx, app, vec![], view);
        let text = view_frame(ctx, app, vec![], view);
        let below = text
            .iter()
            .find(|(text, _)| text == section)
            .unwrap()
            .1
            .bottom();
        let pos = text
            .iter()
            .find(|(text, rect)| text == title && rect.top() >= below)
            .unwrap_or_else(|| panic!("{title} in {section}"))
            .1
            .center();
        let earlier_card = text
            .iter()
            .find(|(_, rect)| (rect.center().y - pos.y).abs() < 1.0 && rect.center().x < pos.x)
            .map(|(_, rect)| rect.center());
        app.actions.clear();
        view_frame(
            ctx,
            app,
            pointer_click(pos, egui::PointerButton::Secondary),
            view,
        );
        // A hovered Play button must not change which item owns the open menu.
        if let Some(pos) = earlier_card {
            view_frame(ctx, app, vec![egui::Event::PointerMoved(pos)], view);
        }
        let text = view_frame(ctx, app, vec![], view);
        // Drawing may request page metadata, independently of the menu gesture.
        app.actions
            .retain(|action| !matches!(action, Action::RequestPlayCounts(_)));
        assert!(
            app.actions.is_empty(),
            "right-click must not navigate or play"
        );
        for label in labels {
            assert!(
                text.iter().any(|(text, _)| text == label),
                "{section}: missing {label}"
            );
        }
        let copy = text
            .iter()
            .find(|(text, _)| text == "Copy link")
            .unwrap_or_else(|| panic!("{section}: no menu for {title}"));
        view_frame(
            ctx,
            app,
            pointer_click(copy.1.center(), egui::PointerButton::Primary),
            view,
        );
        app.actions
            .retain(|action| !matches!(action, Action::RequestPlayCounts(_)));
        assert!(matches!(app.actions.as_slice(), [Action::CopyLink(link)] if link == uri));
    }

    #[test]
    fn library_and_discography_cards_open_their_own_menus() {
        for (page, section, title, uri, labels) in [
            (
                Page::Albums,
                "Albums",
                album(1).name,
                album(1).uri,
                vec!["Add to queue", "Add to playlist", "Shuffle play"],
            ),
            (
                Page::Artists,
                "Artists",
                artist(1).name,
                artist(1).uri,
                vec!["Follow"],
            ),
            (
                Page::Podcasts,
                "Podcasts",
                show(1).name,
                show(1).uri,
                vec!["Add to Your Library"],
            ),
            (
                Page::Artist("art0".into()),
                "Discography",
                album(1).name,
                album(1).uri,
                vec!["Add to queue", "Add to playlist", "Shuffle play"],
            ),
            (
                Page::Artist("art0".into()),
                "Fans also like",
                artist(2).name,
                artist(2).uri,
                vec!["Follow"],
            ),
        ] {
            let (ctx, mut app) = accessible_app(&format!("library-card-{section}"));
            app.open(page);
            fn view(app: &mut App, ui: &mut egui::Ui) {
                if let Page::Artist(id) = app.page().clone() {
                    crate::ui::artist::show(app, ui, &id);
                } else {
                    crate::ui::library::show(app, ui, app.page().clone());
                }
            }
            check_card_menu(&mut app, &ctx, view, section, &title, &uri, &labels);
            app.backend.shutdown();
        }
    }

    #[test]
    fn a_search_result_song_plays_on_its_own_not_the_other_results() {
        use egui::accesskit::{Action as AccessibleAction, Role};
        let (ctx, mut app) = accessible_app("search-song-plays-alone");
        app.open(Page::Search);
        app.search.filter = SearchFilter::Songs;
        let Loadable::Loaded(results) = &app.search.results else {
            panic!("demo search results");
        };
        let songs = results.tracks.as_ref().expect("demo songs").items.clone();
        assert!(songs.len() > 2, "the demo needs several results");
        let chosen = PlayableItem::Track(songs[1].clone());
        let label = format!("Play {}, {}", chosen.name(), chosen.subtitle());
        // Only the search view: its actions stay queued instead of being applied.
        let render = |app: &mut App, events| {
            let mut output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(1280.0, 2200.0),
                    )),
                    events,
                    ..Default::default()
                },
                |ui| crate::ui::search::show(app, ui),
            );
            output.textures_delta.clear();
            output
                .platform_output
                .accesskit_update
                .expect("screen-reader tree")
        };
        render(&mut app, vec![]);
        let tree = render(&mut app, vec![]);
        let row = accessible_node(&tree, &label, Role::Button);
        app.actions.clear();
        render(
            &mut app,
            vec![accessible_action(row, AccessibleAction::Click, None)],
        );
        let played = app.actions.iter().find_map(|action| match action {
            crate::model::Action::PlayFromRow {
                context: RowContext::Uris(uris),
                uri,
                ..
            } => Some((uris.to_vec(), uri.clone())),
            _ => None,
        });
        assert_eq!(
            played,
            Some((vec![chosen.uri().to_string()], chosen.uri().to_string())),
            "a search result is not a queue of the other results"
        );
        app.backend.shutdown();
    }

    #[test]
    fn search_shelves_and_filtered_grids_open_item_menus() {
        for (filter, title, uri, labels) in [
            (
                SearchFilter::Artists,
                artist(1).name,
                artist(1).uri,
                vec!["Follow"],
            ),
            (
                SearchFilter::Albums,
                album(0).name,
                album(0).uri,
                vec!["Add to queue", "Add to Your Library"],
            ),
            (
                SearchFilter::Playlists,
                playlist(1).name,
                playlist(1).uri,
                vec!["Edit details", "Delete"],
            ),
            (
                SearchFilter::Podcasts,
                show(0).name,
                show(0).uri,
                vec!["Add to Your Library"],
            ),
        ] {
            for selected in [SearchFilter::All, filter] {
                let (ctx, mut app) =
                    accessible_app(&format!("search-card-{selected:?}-{filter:?}"));
                app.saved.clear();
                app.search.filter = selected;
                // Keep matching artist subtitles in song rows out of the card lookup.
                if let Loadable::Loaded(results) = &mut app.search.results {
                    results.tracks = None;
                    results.episodes = None;
                }
                let section = if selected == SearchFilter::All {
                    filter.label(crate::i18n::Locale::English)
                } else {
                    "All".into()
                };
                check_card_menu(
                    &mut app,
                    &ctx,
                    crate::ui::search::show,
                    &section,
                    &title,
                    &uri,
                    &labels,
                );
                app.backend.shutdown();
            }
        }
    }

    #[test]
    fn home_json_hides_only_the_chosen_recommendation_shelves() {
        let (ctx, mut app) = accessible_app("home-json-visibility");
        let view = crate::ui::home::show;
        for (made_for_you, recommendations) in
            [(true, true), (false, true), (true, false), (false, false)]
        {
            app.settings.home = serde_json::from_str(&format!(
                r#"{{"made_for_you":{{"visible":{made_for_you}}},"recommendations":{{"visible":{recommendations}}}}}"#
            )).unwrap();
            let size = egui::vec2(1280.0, 3200.0);
            view_frame_sized(&ctx, &mut app, vec![], view, size);
            let text = view_frame_sized(&ctx, &mut app, vec![], view, size);
            for (label, expected) in [
                ("Made for you", made_for_you),
                ("Your top mixes", made_for_you),
                ("New releases", true),
                ("Recommended for you", recommendations),
                ("Liked Songs", true),
                ("Recently played", true),
                ("Your top artists", true),
                ("Your top songs", true),
            ] {
                assert_eq!(
                    text.iter().any(|(text, _)| text == label),
                    expected,
                    "{label}, made_for_you={made_for_you}, recommendations={recommendations}"
                );
            }
        }
        app.backend.shutdown();
    }

    /// #907: the New releases page lists the releases' songs, newest
    /// release first, under a Play button.
    #[test]
    fn the_new_releases_page_lists_the_songs_of_the_releases() {
        let (ctx, mut app) = accessible_app("new-releases-page");
        let view = crate::ui::new_releases::page;
        view_frame(&ctx, &mut app, vec![], view);
        let text = view_frame(&ctx, &mut app, vec![], view);
        let first = app.home.new_release_tracks.get().unwrap()[0].clone();
        assert_eq!(
            first.album.as_ref().map(|album| album.uri.as_str()),
            app.home
                .new_releases
                .get()
                .unwrap()
                .first()
                .map(|album| album.uri.as_str())
        );
        for label in ["New releases", first.name.as_str()] {
            assert!(
                text.iter().any(|(text, _)| text == label),
                "{label} missing from {:?}",
                text.iter().map(|(text, _)| text).collect::<Vec<_>>()
            );
        }
        app.backend.shutdown();
    }

    #[test]
    fn home_cards_open_item_menus() {
        for (section, title, uri, labels) in [
            (
                crate::util::greeting(crate::i18n::Locale::English),
                playlist(1).name,
                playlist(1).uri,
                vec!["Edit details", "Delete"],
            ),
            (
                crate::util::greeting(crate::i18n::Locale::English),
                playlist(0).name,
                playlist(0).uri,
                vec!["Remove from Your Library"],
            ),
            (
                "Made for you".into(),
                playlist(0).name,
                playlist(0).uri,
                vec!["Remove from Your Library"],
            ),
            (
                "Recently played".into(),
                track(5).name,
                track(5).uri,
                vec!["Add to queue", "Add to playlist", "Go to song radio"],
            ),
            (
                "Your top artists".into(),
                artist(1).name,
                artist(1).uri,
                vec!["Follow"],
            ),
        ] {
            let (ctx, mut app) = accessible_app(&format!("home-card-{section}-{title}"));
            check_card_menu(
                &mut app,
                &ctx,
                crate::ui::home::show,
                &section,
                &title,
                &uri,
                &labels,
            );
            app.backend.shutdown();
        }
    }

    #[test]
    fn home_liked_songs_tile_keeps_its_primary_click_only() {
        let (ctx, mut app) = accessible_app("home-liked-tile");
        let view = crate::ui::home::show;
        view_frame(&ctx, &mut app, vec![], view);
        let text = view_frame(&ctx, &mut app, vec![], view);
        let pos = text
            .iter()
            .find(|(text, _)| text == "Liked Songs")
            .unwrap()
            .1
            .center();
        app.actions.clear();
        view_frame(
            &ctx,
            &mut app,
            pointer_click(pos, egui::PointerButton::Secondary),
            view,
        );
        let text = view_frame(&ctx, &mut app, vec![], view);
        assert!(app.actions.is_empty());
        assert!(!text.iter().any(|(text, _)| text == "Copy link"));
        view_frame(
            &ctx,
            &mut app,
            pointer_click(pos, egui::PointerButton::Primary),
            view,
        );
        assert!(matches!(
            app.actions.as_slice(),
            [Action::Open(Page::LikedSongs)]
        ));
        app.backend.shutdown();
    }

    fn frame_events(ctx: &egui::Context, app: &mut App, events: Vec<egui::Event>) {
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(1280.0, 800.0),
            )),
            events,
            ..Default::default()
        };
        let mut output = ctx.run_ui(input, |ui| {
            app.frame_ui(ui);
        });
        output.textures_delta.clear();
    }

    /// Runs the whole app long enough for the Home map to come to rest,
    /// and returns the last frame's screen-reader tree.
    #[cfg(feature = "demo")]
    fn settled_map(
        ctx: &egui::Context,
        app: &mut App,
        events: Vec<egui::Event>,
    ) -> egui::accesskit::TreeUpdate {
        accessible_frame(ctx, app, events);
        for _ in 0..120 {
            accessible_frame(ctx, app, vec![]);
        }
        accessible_frame(ctx, app, vec![])
    }

    /// Where the Home map draws the node named `name`, if it is in view.
    /// The sidebar's rows and the map's own buttons lie elsewhere.
    #[cfg(feature = "demo")]
    fn map_node(tree: &egui::accesskit::TreeUpdate, name: &str) -> Option<egui::Rect> {
        map_nodes(tree)
            .into_iter()
            .find(|(label, _)| label == name || label.starts_with(&format!("{name}, ")))
            .map(|(_, rect)| rect)
    }

    #[cfg(feature = "demo")]
    fn map_nodes(tree: &egui::accesskit::TreeUpdate) -> Vec<(String, egui::Rect)> {
        // The map starts under its own choices (Tree, Circles, Recently
        // played…), which sit lower when a row stands over the page.
        let top = tree
            .nodes
            .iter()
            .filter(|(_, node)| {
                node.role() == egui::accesskit::Role::RadioButton && node.label() == Some("Tree")
            })
            .filter_map(|(_, node)| node.bounds())
            .filter(|bounds| (bounds.x0 + bounds.x1) / 2.0 > 274.0)
            .map(|bounds| bounds.y1 as f32)
            .fold(195.0f32, f32::max);
        tree.nodes
            .iter()
            .filter_map(|(_, node)| {
                let bounds = node.bounds()?;
                let rect = egui::Rect::from_min_max(
                    egui::pos2(bounds.x0 as f32, bounds.y0 as f32),
                    egui::pos2(bounds.x1 as f32, bounds.y1 as f32),
                );
                let label = node.label()?;
                (node.role() == egui::accesskit::Role::Button
                    && rect.center().x > 274.0
                    && rect.center().y > top
                    && rect.center().y < 690.0)
                    .then(|| (label.to_string(), rect))
            })
            .collect()
    }

    /// The Home map shows what the Library's filters list, in focus, with
    /// the other kinds further out; with Only, nothing else. The ticked
    /// kinds and the map's choices are kept with the settings.
    /// The map's choices show their icons and names where they fit on one
    /// line, and their icons alone where the names would wrap; the group
    /// labels keep their words, and every choice its name and its use.
    #[cfg(feature = "demo")]
    #[test]
    fn the_home_maps_choices_turn_to_icons_where_their_names_would_wrap() {
        use egui::accesskit::{Action as Do, Role};
        let (ctx, mut app) = accessible_app("map-toolbar-icons");
        apply_flags(&mut app, None, Some("playlist-map,folders"));
        let names = [
            "Tree",
            "Circles",
            "Time listened",
            "Zoom in",
            "Only selected",
        ];
        // The words painted and the screen-reader tree, in a window `width`
        // wide.
        let frame = |app: &mut App, width: f32, events: Vec<egui::Event>| {
            fn texts(shape: &egui::epaint::Shape, out: &mut Vec<String>) {
                match shape {
                    egui::epaint::Shape::Text(text) => out.push(text.galley.job.text.clone()),
                    egui::epaint::Shape::Vec(shapes) => {
                        shapes.iter().for_each(|shape| texts(shape, out))
                    }
                    _ => {}
                }
            }
            let mut last = None;
            for events in [events, Vec::new(), Vec::new()] {
                let mut output = ctx.run_ui(
                    egui::RawInput {
                        screen_rect: Some(egui::Rect::from_min_size(
                            egui::Pos2::ZERO,
                            egui::vec2(width, 800.0),
                        )),
                        events,
                        ..Default::default()
                    },
                    |ui| app.frame_ui(ui),
                );
                output.textures_delta.clear();
                last = Some(output);
            }
            let output = last.unwrap();
            let mut painted = Vec::new();
            output
                .shapes
                .iter()
                .for_each(|shape| texts(&shape.shape, &mut painted));
            (output.platform_output.accesskit_update.unwrap(), painted)
        };
        let (_, painted) = frame(&mut app, 1600.0, vec![]);
        for name in names {
            assert!(
                painted.iter().any(|text| text == name),
                "{name}: {painted:?}"
            );
        }
        let (tree, painted) = frame(&mut app, 960.0, vec![]);
        for name in names {
            assert!(
                !painted.iter().any(|text| text == name),
                "{name}: {painted:?}"
            );
        }
        assert!(
            painted.iter().any(|text| text == "Open folder:"),
            "the group labels keep their words"
        );
        let listened = accessible_node(&tree, "Time listened", Role::CheckBox);
        frame(
            &mut app,
            960.0,
            vec![accessible_action(listened, Do::Click, None)],
        );
        assert!(app.settings.home.map_listening, "the icon still works");
        app.backend.shutdown();
    }

    #[cfg(feature = "demo")]
    #[test]
    fn the_home_map_follows_the_library_filters_and_keeps_them() {
        use crate::settings::{LibraryShelf, MapFocus};
        use egui::accesskit::{Action as Do, Role};
        let (ctx, mut app) = accessible_app("map-filters");
        apply_flags(&mut app, None, Some("playlist-map,folders"));
        let album = app.library.albums.items[0].album.name.clone();
        let tree = settled_map(&ctx, &mut app, vec![]);
        assert!(map_node(&tree, "Late night focus").is_some());
        assert!(
            map_node(&tree, &album).is_none(),
            "albums wait outside the view"
        );
        assert!(
            app.playlist_map
                .draws(&app.library.albums.items[0].album.uri)
        );

        let albums = accessible_node(&tree, "Albums", Role::CheckBox);
        let tree = settled_map(
            &ctx,
            &mut app,
            vec![accessible_action(albums, Do::Click, None)],
        );
        assert_eq!(
            app.settings.library_kinds,
            [LibraryShelf::Playlists, LibraryShelf::Albums]
        );
        assert!(
            map_node(&tree, &album).is_some(),
            "a ticked kind comes into view"
        );
        assert!(map_node(&tree, "Late night focus").is_some());

        let only = accessible_nth(&tree, "Only selected", Role::RadioButton, 1);
        let tree = accessible_frame(
            &ctx,
            &mut app,
            vec![accessible_action(only, Do::Click, None)],
        );
        assert_eq!(app.settings.home.map_filters, MapFocus::Only);
        let playlists = accessible_node(&tree, "Playlists", Role::CheckBox);
        let tree = settled_map(
            &ctx,
            &mut app,
            vec![accessible_action(playlists, Do::Click, None)],
        );
        assert_eq!(app.settings.library_kinds, [LibraryShelf::Albums]);
        assert!(map_node(&tree, &album).is_some());
        assert!(
            !app.playlist_map.draws("spotify:playlist:pl1"),
            "with Only, what the filters leave out leaves the map"
        );

        let kept: Settings =
            serde_json::from_str(&serde_json::to_string(&app.settings).unwrap()).unwrap();
        assert_eq!(kept.library_kinds, [LibraryShelf::Albums]);
        assert_eq!(kept.home.map_filters, MapFocus::Only);
        let older: Settings = serde_json::from_str("{}").unwrap();
        assert_eq!(older.library_kinds, [LibraryShelf::Playlists]);
        app.backend.shutdown();
    }

    /// With Shift, scrolling down turns the map clockwise and up counter-
    /// clockwise; Ctrl the other way; Ctrl turns the map clockwise swaps
    /// them. It turns about the centre node, which stays put, or about the
    /// pointer once Alt is pressed over the map (or while it is held, with
    /// Hold Alt). Alt alone leaves the wheel zooming.
    #[cfg(feature = "demo")]
    #[test]
    fn shift_and_ctrl_turn_the_map_and_alt_turns_it_about_the_pointer() {
        use egui::Modifiers;
        let pi = std::f32::consts::PI;
        // (keys on the wheel, wheel (positive is up), Turn the map about
        // the pointer, reversed, Hold Alt, press Alt first): which way it
        // turns (1 clockwise) and what stays put, the pointer's node or
        // the centre node.
        #[derive(Clone, Copy, PartialEq, Debug)]
        enum Stays {
            Pointer,
            Centre,
        }
        let cases = [
            (
                Modifiers::SHIFT,
                -2.0,
                false,
                false,
                false,
                false,
                1.0,
                Stays::Centre,
            ),
            (
                Modifiers::SHIFT,
                2.0,
                false,
                false,
                false,
                false,
                -1.0,
                Stays::Centre,
            ),
            (
                Modifiers::CTRL,
                -2.0,
                false,
                false,
                false,
                false,
                -1.0,
                Stays::Centre,
            ),
            (
                Modifiers::CTRL,
                2.0,
                false,
                false,
                false,
                false,
                1.0,
                Stays::Centre,
            ),
            (
                Modifiers::SHIFT,
                -2.0,
                false,
                true,
                false,
                false,
                -1.0,
                Stays::Centre,
            ),
            (
                Modifiers::SHIFT,
                -2.0,
                true,
                false,
                false,
                false,
                1.0,
                Stays::Pointer,
            ),
            (
                Modifiers::SHIFT,
                -2.0,
                false,
                false,
                false,
                true,
                1.0,
                Stays::Pointer,
            ),
            (
                Modifiers::SHIFT,
                -2.0,
                true,
                false,
                false,
                true,
                1.0,
                Stays::Centre,
            ),
            (
                Modifiers::SHIFT | Modifiers::ALT,
                -2.0,
                false,
                false,
                true,
                false,
                1.0,
                Stays::Pointer,
            ),
            (
                Modifiers::SHIFT,
                -2.0,
                false,
                false,
                true,
                true,
                1.0,
                Stays::Centre,
            ),
        ];
        for (index, (keys, wheel, at_pointer, reversed, hold, press_alt, way, stays)) in
            cases.into_iter().enumerate()
        {
            let (ctx, mut app) = accessible_app(&format!("map-turn-{index}"));
            apply_flags(&mut app, None, Some("playlist-map,folders"));
            // Only what the filters list, so the two playlists and the
            // centre stay in view however the map turns.
            app.settings.home.map_filters = crate::settings::MapFocus::Only;
            app.settings.home.map_turn_at_pointer = at_pointer;
            app.settings.home.map_turn_reversed = reversed;
            app.settings.home.map_alt_hold = hold;
            let tree = settled_map(&ctx, &mut app, vec![]);
            let a = map_node(&tree, "Late night focus").expect("one playlist on the map");
            let b = map_node(&tree, "Sunday morning").expect("another");
            let root = map_node(&tree, "Library").expect("the centre node");
            let before = b.center() - a.center();
            if press_alt {
                accessible_frame(
                    &ctx,
                    &mut app,
                    vec![
                        egui::Event::PointerMoved(a.center()),
                        egui::Event::ModifiersChanged(Modifiers::ALT),
                    ],
                );
                accessible_frame(
                    &ctx,
                    &mut app,
                    vec![egui::Event::ModifiersChanged(Modifiers::NONE)],
                );
            }
            let turn = vec![
                egui::Event::PointerMoved(a.center()),
                egui::Event::ModifiersChanged(keys),
                egui::Event::MouseWheel {
                    unit: egui::MouseWheelUnit::Line,
                    delta: egui::vec2(0.0, wheel),
                    modifiers: keys,
                    phase: egui::TouchPhase::Move,
                },
            ];
            settled_map(&ctx, &mut app, turn);
            let tree = settled_map(
                &ctx,
                &mut app,
                vec![
                    egui::Event::ModifiersChanged(Modifiers::NONE),
                    egui::Event::PointerGone,
                ],
            );
            let a2 = map_node(&tree, "Late night focus").expect("still on the map");
            let b2 = map_node(&tree, "Sunday morning").expect("still on the map");
            let root2 = map_node(&tree, "Library").expect("still on the map");
            let after = b2.center() - a2.center();
            assert!(
                (after.length() - before.length()).abs() < 1.5,
                "case {index}: turned without zooming: {before:?} became {after:?}"
            );
            let turned = (after.angle() - before.angle() + pi).rem_euclid(2.0 * pi) - pi;
            assert!(
                turned * way > 0.1,
                "case {index}: turned {turned}, expected the sign of {way}"
            );
            let (kept, other) = match stays {
                Stays::Pointer => (a2.center() - a.center(), root2.center() - root.center()),
                Stays::Centre => (root2.center() - root.center(), a2.center() - a.center()),
            };
            assert!(
                kept.length() < 1.5,
                "case {index}: {stays:?} stays put, moved {kept:?}"
            );
            assert!(
                other.length() > 1.5,
                "case {index}: the other point moves, by {other:?}"
            );
            app.backend.shutdown();
        }

        // Alt alone zooms.
        let (ctx, mut app) = accessible_app("map-turn-alt-zooms");
        apply_flags(&mut app, None, Some("playlist-map,folders"));
        let tree = settled_map(&ctx, &mut app, vec![]);
        let a = map_node(&tree, "Late night focus").unwrap();
        let b = map_node(&tree, "Sunday morning").unwrap();
        let before = b.center() - a.center();
        settled_map(
            &ctx,
            &mut app,
            vec![
                egui::Event::PointerMoved(a.center()),
                egui::Event::MouseWheel {
                    unit: egui::MouseWheelUnit::Line,
                    delta: egui::vec2(0.0, 2.0),
                    modifiers: Modifiers::ALT,
                    phase: egui::TouchPhase::Move,
                },
            ],
        );
        let tree = settled_map(&ctx, &mut app, vec![egui::Event::PointerGone]);
        let after = map_node(&tree, "Sunday morning").unwrap().center()
            - map_node(&tree, "Late night focus").unwrap().center();
        assert!(
            (after.angle() - before.angle()).abs() < 0.01,
            "Alt alone does not turn"
        );
        assert!(
            (after.length() - before.length()).abs() > 1.5,
            "Alt alone zooms: {before:?} {after:?}"
        );
        app.backend.shutdown();
    }

    /// The map's bar shows what it turns about, named for screen
    /// readers and in its tooltip: the centre, then, after Alt is pressed
    /// over the map, the pointer.
    #[cfg(feature = "demo")]
    #[test]
    fn the_maps_bar_shows_what_it_turns_about() {
        let (ctx, mut app) = accessible_app("map-turn-icon");
        apply_flags(&mut app, None, Some("playlist-map,folders"));
        let named = |tree: &egui::accesskit::TreeUpdate, label: &str| {
            tree.nodes.iter().any(|(_, node)| {
                node.label().is_some_and(|text| text == label)
                    || node.value().is_some_and(|text| text == label)
            })
        };
        let bounds = |tree: &egui::accesskit::TreeUpdate, label: &str| {
            tree.nodes.iter().find_map(|(_, node)| {
                let bounds = node.bounds()?;
                (node.label().is_some_and(|text| text == label)
                    || node.value().is_some_and(|text| text == label))
                .then(|| {
                    egui::Rect::from_min_max(
                        egui::pos2(bounds.x0 as f32, bounds.y0 as f32),
                        egui::pos2(bounds.x1 as f32, bounds.y1 as f32),
                    )
                })
            })
        };
        let tree = settled_map(&ctx, &mut app, vec![]);
        assert!(named(&tree, "Turns about the center"));
        assert!(!named(&tree, "Turns about the pointer"));
        // It sits on the bar with the view choices, at its right-hand end,
        // level with the first of them and as tall, not in the map itself.
        let indicator = bounds(&tree, "Turns about the center").unwrap();
        let first = bounds(&tree, "Tree").unwrap();
        assert!(
            (indicator.center().y - first.center().y).abs() < 1.0,
            "level with the choices: {indicator:?} {first:?}"
        );
        assert!((indicator.height() - first.height()).abs() < 1.0);
        assert!(indicator.left() > first.right() + 200.0, "{indicator:?}");
        let map = map_nodes(&tree)
            .into_iter()
            .map(|(_, rect)| rect)
            .reduce(|a, b| a.union(b))
            .unwrap();
        assert!(!indicator.intersects(map), "{indicator:?} {map:?}");
        let over = map_node(&tree, "Late night focus").unwrap().center();
        accessible_frame(
            &ctx,
            &mut app,
            vec![
                egui::Event::PointerMoved(over),
                egui::Event::ModifiersChanged(egui::Modifiers::ALT),
            ],
        );
        let tree = settled_map(
            &ctx,
            &mut app,
            vec![egui::Event::ModifiersChanged(egui::Modifiers::NONE)],
        );
        assert!(named(&tree, "Turns about the pointer"));
        assert!(!named(&tree, "Turns about the center"));
        app.backend.shutdown();
    }

    /// The relation graph reads each playlist's songs a page at a time and
    /// places playlists that share more of them closer: two that share
    /// most, one that shares a song, and the rest that share none.
    #[cfg(feature = "demo")]
    #[test]
    fn the_relation_graph_places_playlists_by_the_songs_they_share() {
        use crate::api::models::{Page, PlayableItem, PlaylistItem, Track};
        use crate::backend::ApiResponse;
        use crate::settings::MapLayout;
        let (ctx, mut app) = accessible_app("relation-graph");
        apply_flags(&mut app, None, Some("playlist-map,folders"));
        app.settings.home.map_layout = MapLayout::Graph;
        let songs_of = |id: &str| -> Vec<String> {
            let named: &[&str] = match id {
                "pl1" => &["a", "b", "c", "d"],
                "pl2" => &["a", "b", "c", "e"],
                "pl3" => &["a", "x1", "x2"],
                _ => &[],
            };
            if named.is_empty() {
                vec![format!("only-{id}")]
            } else {
                named.iter().map(|song| song.to_string()).collect()
            }
        };
        settled_map(&ctx, &mut app, vec![]);
        let mut answered = 0;
        for _ in 0..60 {
            accessible_frame(&ctx, &mut app, vec![]);
            let Some((id, offset)) = app.relation_songs.asked.clone() else {
                break;
            };
            let items = songs_of(&id)
                .into_iter()
                .map(|song| PlaylistItem {
                    item: Some(PlayableItem::Track(Track {
                        uri: format!("spotify:track:{song}"),
                        ..Default::default()
                    })),
                    ..Default::default()
                })
                .collect::<Vec<_>>();
            let total = items.len() as u32;
            app.answer(ApiResponse::PlaylistSongs {
                id,
                offset,
                result: Ok(Page {
                    items,
                    total,
                    limit: 100,
                    offset,
                    next: None,
                }),
            });
            answered += 1;
        }
        assert!(answered >= 4, "each playlist was asked for: {answered}");
        assert!(app.relation_songs.asked.is_none(), "all read");
        let tree = settled_map(&ctx, &mut app, vec![]);
        let at = |name: &str| map_node(&tree, name).expect(name).center();
        let near = (at("Late night focus") - at("Sunday morning")).length();
        let one = (at("Late night focus") - at("Running 2026")).length();
        let none = (at("Late night focus") - at("Release Radar")).length();
        assert!(near < one, "three shared sit closer than one: {near} {one}");
        assert!(one < none, "one shared closer than none: {one} {none}");
        app.backend.shutdown();
    }

    /// Bigger nodes near the centre, on by default, draws the Library's own
    /// playlists clearly larger on screen in Tree and Circles than with it
    /// off, and those in a folder grow less than those beside it, so the two
    /// levels differ more than before rather than the map only zooming.
    #[cfg(feature = "demo")]
    #[test]
    fn nodes_grow_nearer_the_centre_of_the_map() {
        use crate::settings::MapLayout;
        let older: crate::settings::Settings = serde_json::from_str("{}").unwrap();
        assert!(older.home.map_bigger_near_centre, "on by default");
        for layout in [MapLayout::Tree, MapLayout::Circles] {
            let size = |on: bool, name: &str| {
                let (ctx, mut app) = accessible_app(&format!("map-centre-{layout:?}-{on}"));
                apply_flags(&mut app, None, Some("playlist-map,folders"));
                app.settings.home.map_layout = layout;
                app.settings.home.map_bigger_near_centre = on;
                let tree = settled_map(&ctx, &mut app, vec![]);
                let size = map_node(&tree, name).map(|rect| rect.width());
                app.backend.shutdown();
                size.unwrap_or_else(|| panic!("{layout:?} {on}: {name}"))
            };
            let (top_on, top_off) = (size(true, "Release Radar"), size(false, "Release Radar"));
            assert!(
                top_on > top_off * 1.4,
                "{layout:?}: a top playlist grows: {top_off} to {top_on}"
            );
            let (inner_on, inner_off) = (
                size(true, "Late night focus"),
                size(false, "Late night focus"),
            );
            assert!(
                inner_on / inner_off < top_on / top_off,
                "{layout:?}: one in a folder grows less than one beside it"
            );
            assert!(
                (top_on / inner_on) > (top_off / inner_off) * 1.3,
                "{layout:?}: the levels differ clearly"
            );
        }
    }

    /// With Bigger nodes near the centre, a large Library's Tree covers at
    /// least twice as much of the map, and sizes step down from the centre:
    /// the root larger than a folder on the ring, which is larger than a
    /// folder inside it.
    #[cfg(feature = "demo")]
    #[test]
    fn bigger_nodes_fill_a_large_tree_and_step_down_from_the_root() {
        use crate::settings::{MapLayout, MapLeaves};
        let measure = |on: bool, leaves: MapLeaves| {
            let (ctx, mut app) = accessible_app(&format!("map-cover-{on}-{leaves:?}"));
            apply_flags(&mut app, None, Some("big-library"));
            app.settings.home.map_layout = MapLayout::Tree;
            app.settings.home.map_leaves = leaves;
            app.settings.home.map_bigger_near_centre = on;
            let tree = settled_map(&ctx, &mut app, vec![]);
            let nodes = map_nodes(&tree);
            let area: f32 = nodes
                .iter()
                .map(|(_, rect)| std::f32::consts::PI * (rect.width() / 2.0).powi(2))
                .sum();
            let extent = nodes.iter().fold(egui::Rect::NOTHING, |b, (_, r)| b.union(*r));
            let widest = |prefix: &str| {
                nodes
                    .iter()
                    .filter(|(label, _)| label.starts_with(prefix))
                    .map(|(_, rect)| rect.width())
                    .fold(0.0f32, f32::max)
            };
            let sizes = (widest("Library"), widest("Folder "), widest("Inside "));
            app.backend.shutdown();
            (area / extent.area(), sizes)
        };
        // Packed nodes cover twice as much; laid out in lines, which
        // spread further, still clearly more.
        for (leaves, more) in [(MapLeaves::Clump, 2.0), (MapLeaves::Line, 1.6)] {
            let (off, _) = measure(false, leaves);
            let (on, (root, folder, inner)) = measure(true, leaves);
            assert!(on > off * more, "{leaves:?}: covers {off:.3} off, {on:.3} on");
            assert!(root > folder && folder > inner, "{leaves:?}: {root} > {folder} > {inner}");
        }
    }

    /// A notch of the wheel turns the map over a few frames, not at once,
    /// and comes to the same turn in the end.
    #[cfg(feature = "demo")]
    #[test]
    fn a_wheel_notch_turns_the_map_smoothly() {
        let pi = std::f32::consts::PI;
        let (ctx, mut app) = accessible_app("map-turn-smooth");
        apply_flags(&mut app, None, Some("playlist-map,folders"));
        let angle = |tree: &egui::accesskit::TreeUpdate| {
            let a = map_node(tree, "Late night focus").unwrap().center();
            let b = map_node(tree, "Sunday morning").unwrap().center();
            (b - a).angle()
        };
        let tree = settled_map(&ctx, &mut app, vec![]);
        let start = angle(&tree);
        let notch = vec![
            egui::Event::PointerMoved(map_node(&tree, "Late night focus").unwrap().center()),
            egui::Event::MouseWheel {
                unit: egui::MouseWheelUnit::Line,
                delta: egui::vec2(0.0, -1.0),
                modifiers: egui::Modifiers::SHIFT,
                phase: egui::TouchPhase::Move,
            },
        ];
        let turned = |tree: &egui::accesskit::TreeUpdate| {
            (angle(tree) - start + pi).rem_euclid(2.0 * pi) - pi
        };
        accessible_frame(&ctx, &mut app, notch);
        let first = turned(&accessible_frame(
            &ctx,
            &mut app,
            vec![egui::Event::PointerGone],
        ));
        let tree = settled_map(&ctx, &mut app, vec![]);
        let last = turned(&tree);
        assert!(last > 0.05, "it turned: {last}");
        assert!(
            first < last * 0.8,
            "the first frames turn part of it: {first} of {last}"
        );
        app.backend.shutdown();
    }

    /// Clicking a folder on the map opens it as the root: what it holds in
    /// view and the rest further out, or, with Only, the rest shrinking
    /// away. Clicking the root goes back out.
    #[cfg(feature = "demo")]
    #[test]
    fn a_folder_opened_on_the_map_is_its_root() {
        use crate::settings::MapLayout;
        use egui::accesskit::{Action as Do, Role};
        for layout in [MapLayout::Tree, MapLayout::Circles] {
            let (ctx, mut app) = accessible_app(&format!("map-folder-{layout:?}"));
            apply_flags(&mut app, None, Some("playlist-map,folders"));
            app.settings.home.map_layout = layout;
            let tree = settled_map(&ctx, &mut app, vec![]);
            let folder = map_node(&tree, "Focus").expect("the folder on the map");
            let tree = settled_map(
                &ctx,
                &mut app,
                pointer_click(folder.center(), egui::PointerButton::Primary),
            );
            assert_eq!(app.library_folder.as_deref(), Some("f1"));
            assert!(map_node(&tree, "Late night focus").is_some());
            assert!(map_node(&tree, "Sunday morning").is_some());
            assert!(
                map_node(&tree, "Release Radar").is_none(),
                "the rest is out of view"
            );
            assert!(app.playlist_map.draws("spotify:playlist:pl4"));

            let only = accessible_nth(&tree, "Only selected", Role::RadioButton, 0);
            accessible_frame(
                &ctx,
                &mut app,
                vec![accessible_action(only, Do::Click, None)],
            );
            accessible_frame(&ctx, &mut app, vec![]);
            assert!(
                app.playlist_map.draws("spotify:playlist:pl4"),
                "it shrinks away"
            );
            let tree = settled_map(&ctx, &mut app, vec![]);
            assert!(!app.playlist_map.draws("spotify:playlist:pl4"));
            assert!(map_node(&tree, "Late night focus").is_some());

            let root = map_node(&tree, "Focus").expect("the folder is the root");
            settled_map(
                &ctx,
                &mut app,
                pointer_click(root.center(), egui::PointerButton::Primary),
            );
            assert_eq!(app.library_folder, None);
            app.backend.shutdown();
        }
    }

    /// Folders in colour, on by default, gives each folder its colour, which
    /// the Library's folders show too; a click on a folder's band in the
    /// tree opens it, as a click on its name does. Colours from the top of
    /// the Library are off by default.
    #[cfg(feature = "demo")]
    #[test]
    fn a_folders_band_has_its_colour_and_opens_it() {
        let older: crate::settings::Settings = serde_json::from_str("{}").unwrap();
        assert!(older.home.map_folder_bands, "on by default");
        assert!(older.home.sidebar_folder_colours, "on by default");
        assert!(!older.home.map_absolute_colours, "off by default");
        let (ctx, mut app) = accessible_app("map-bands");
        apply_flags(&mut app, None, Some("playlist-map,folders"));
        app.settings.home.map_layout = crate::settings::MapLayout::Tree;
        assert!(crate::ui::playlist_map::folder_colours(&app).contains_key("f1"));
        // Between the folder and what it holds, on its band, off anything
        // drawn on it.
        let bare_point = |tree: &egui::accesskit::TreeUpdate| {
            let folder = map_node(tree, "Focus").expect("the folder on the map");
            let inside = map_node(tree, "Late night focus").expect("what it holds");
            let nodes = map_nodes(tree);
            let along = inside.center() - folder.center();
            let across = egui::vec2(-along.y, along.x).normalized();
            (1..10)
                .flat_map(|step| {
                    [0.0, 6.0, -6.0, 12.0, -12.0].map(|off| {
                        folder.center() + along * (step as f32 / 10.0) + across * off
                    })
                })
                .find(|at| nodes.iter().all(|(_, rect)| !rect.contains(*at)))
                .expect("a bare point of the band")
        };
        app.settings.home.map_folder_bands = false;
        let tree = settled_map(&ctx, &mut app, vec![]);
        let on_band = bare_point(&tree);
        settled_map(
            &ctx,
            &mut app,
            pointer_click(on_band, egui::PointerButton::Primary),
        );
        assert_eq!(app.library_folder, None, "without colours, no bands");

        app.settings.home.map_folder_bands = true;
        let tree = settled_map(&ctx, &mut app, vec![]);
        assert_eq!(bare_point(&tree), on_band, "the colours move nothing");
        settled_map(
            &ctx,
            &mut app,
            pointer_click(on_band, egui::PointerButton::Primary),
        );
        assert_eq!(app.library_folder.as_deref(), Some("f1"));
        app.backend.shutdown();
    }

    /// In the tree, a playlist let go anywhere in a folder's slice, off
    /// every node, goes into that folder, and the slice lights up while it
    /// would (round 167; before, only the folder's own circle took it).
    /// Without slices drawn there is no slice to drop on.
    #[cfg(feature = "demo")]
    #[test]
    fn a_playlist_dropped_anywhere_in_a_folders_slice_goes_into_it() {
        use crate::folders::Row;
        let (ctx, mut app) = accessible_app("map-slice-drop");
        apply_flags(&mut app, None, Some("playlist-map,folders"));
        app.settings.home.map_layout = crate::settings::MapLayout::Tree;
        app.local_ready = true;
        app.auth = AuthStatus::Connected {
            username: "demo".into(),
        };
        let rows = app.rootlist.clone();
        app.adopt_rootlist_offline(rows);
        assert!(app.folders_editable());
        let name = app
            .library
            .playlists
            .get()
            .and_then(|list| list.iter().find(|playlist| playlist.id == "pl4"))
            .expect("pl4")
            .name
            .clone();
        let pl4 = Row::Playlist("spotify:playlist:pl4".into());
        assert_eq!(crate::folders::parent(&app.rootlist, &pl4), None);

        // On Focus's slice, well clear of every node: out from the centre
        // along the line of what Focus holds, past its last playlist,
        // where its colour still reaches over the names.
        let bare_point = |tree: &egui::accesskit::TreeUpdate| {
            let root = map_node(tree, "Library").expect("the centre");
            let inside = map_node(tree, "Late night focus").expect("what Focus holds");
            let nodes = map_nodes(tree);
            let along = inside.center() - root.center();
            let across = egui::vec2(-along.y, along.x).normalized();
            (10..30)
                .flat_map(|step| {
                    [0.0, 4.0, -4.0].map(|off| {
                        root.center() + along * (step as f32 / 10.0) + across * off
                    })
                })
                .find(|at| {
                    nodes
                        .iter()
                        .all(|(_, rect)| !rect.expand(12.0).contains(*at))
                })
                .expect("a bare point of the slice")
        };
        let button = |pos, pressed| egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        let drag = |app: &mut App, from: egui::Pos2, to: egui::Pos2| -> Option<String> {
            frame_events(
                &ctx,
                app,
                vec![egui::Event::PointerMoved(from), button(from, true)],
            );
            for step in 1..=10 {
                let at = from + (to - from) * (step as f32 / 10.0);
                frame_events(&ctx, app, vec![egui::Event::PointerMoved(at)]);
            }
            assert!(app.playlist_map.moving(), "it is being moved");
            let lit = app.playlist_map.lit_slice().map(str::to_string);
            frame_events(&ctx, app, vec![button(to, false)]);
            for _ in 0..3 {
                frame_events(&ctx, app, vec![]);
            }
            lit
        };

        // No slices drawn: let go there, it stays where it was.
        app.settings.home.map_folder_backgrounds = false;
        let tree = settled_map(&ctx, &mut app, vec![]);
        let from = map_node(&tree, &name).expect("pl4 in view").center();
        let to = bare_point(&tree);
        assert_eq!(drag(&mut app, from, to), None, "no slice to light");
        assert_eq!(crate::folders::parent(&app.rootlist, &pl4), None);

        app.settings.home.map_folder_backgrounds = true;
        let tree = settled_map(&ctx, &mut app, vec![]);
        let from = map_node(&tree, &name).expect("pl4 in view").center();
        let to = bare_point(&tree);
        assert_eq!(drag(&mut app, from, to).as_deref(), Some("f1"), "lit");
        assert_eq!(
            crate::folders::parent(&app.rootlist, &pl4).as_deref(),
            Some("f1"),
            "dropped on Focus's slice, it is in Focus"
        );
        app.backend.shutdown();
    }

    /// A right click (on a phone, a long press) on a folder's band opens the
    /// menu its node has, with "New playlist here", and leaves it shut.
    #[cfg(feature = "demo")]
    #[test]
    fn a_right_click_on_a_folders_band_offers_a_new_playlist_in_it() {
        let (ctx, mut app) = accessible_app("map-band-menu");
        apply_flags(&mut app, None, Some("playlist-map,folders"));
        app.settings.home.map_layout = crate::settings::MapLayout::Tree;
        // Folders change over a playback session, signed in.
        app.local_ready = true;
        app.auth = AuthStatus::Connected {
            username: "demo".into(),
        };
        let rows = app.rootlist.clone();
        app.adopt_rootlist_offline(rows);
        assert!(app.folders_editable());
        let offered = |tree: &egui::accesskit::TreeUpdate| {
            tree.nodes
                .iter()
                .any(|(_, node)| node.label() == Some("New playlist here"))
        };
        let right_click = |app: &mut App, at: egui::Pos2| {
            let right = |pressed| egui::Event::PointerButton {
                pos: at,
                button: egui::PointerButton::Secondary,
                pressed,
                modifiers: egui::Modifiers::NONE,
            };
            accessible_frame(&ctx, app, vec![egui::Event::PointerMoved(at), right(true)]);
            accessible_frame(&ctx, app, vec![right(false)]);
            accessible_frame(&ctx, app, vec![])
        };
        let tree = settled_map(&ctx, &mut app, vec![]);
        assert!(!offered(&tree));
        // Between the folder and what it holds, on its band, off anything
        // drawn on it.
        let folder = map_node(&tree, "Focus").expect("the folder on the map");
        let inside = map_node(&tree, "Late night focus").expect("what it holds");
        let nodes = map_nodes(&tree);
        let along = inside.center() - folder.center();
        let across = egui::vec2(-along.y, along.x).normalized();
        let on_band = (1..10)
            .flat_map(|step| {
                [0.0, 6.0, -6.0, 12.0, -12.0]
                    .map(|off| folder.center() + along * (step as f32 / 10.0) + across * off)
            })
            .find(|at| nodes.iter().all(|(_, rect)| !rect.contains(*at)))
            .expect("a bare point of the band");
        assert!(offered(&right_click(&mut app, on_band)), "the band's menu");
        assert_eq!(app.library_folder, None, "the folder stays shut");

        app.backend.shutdown();
    }

    /// On a phone, laid out as its panes, a finger held still on a
    /// folder's band opens the band's menu, as a right click does on a
    /// computer, and the menu stays once the finger lifts; with frames
    /// drawn all the while, or only those the app asks for. Folders change
    /// only with playback set up, so signed out a folder has no menu, on
    /// its node or its band.
    #[cfg(feature = "demo")]
    #[test]
    fn a_long_press_on_a_folders_band_opens_its_menu_on_a_phone() {
        let phone_frame = |ctx: &egui::Context, app: &mut App, time: f64, events| {
            let mut output = ctx.run_ui(
                egui::RawInput {
                    time: Some(time),
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(412.0, 915.0),
                    )),
                    events,
                    ..Default::default()
                },
                |ui| app.frame_ui(ui),
            );
            output.textures_delta.clear();
            let wait = output
                .viewport_output
                .get(&egui::ViewportId::ROOT)
                .map_or(std::time::Duration::MAX, |viewport| viewport.repaint_delay);
            (
                output
                    .platform_output
                    .accesskit_update
                    .expect("screen-reader tree"),
                wait,
            )
        };
        let buttons = |tree: &egui::accesskit::TreeUpdate| -> Vec<(String, egui::Rect)> {
            tree.nodes
                .iter()
                .filter(|(_, node)| node.role() == egui::accesskit::Role::Button)
                .filter_map(|(_, node)| {
                    let bounds = node.bounds()?;
                    Some((
                        node.label()?.to_string(),
                        egui::Rect::from_min_max(
                            egui::pos2(bounds.x0 as f32, bounds.y0 as f32),
                            egui::pos2(bounds.x1 as f32, bounds.y1 as f32),
                        ),
                    ))
                })
                .collect()
        };
        let offered = |tree: &egui::accesskit::TreeUpdate| {
            tree.nodes
                .iter()
                .any(|(_, node)| node.label() == Some("New playlist here"))
        };
        crate::ui::phone::panes::TEST_PANES.with(|panes| panes.set(true));
        for frames_while_held in [true, false] {
            let (ctx, mut app) = accessible_app("phone-band-press");
            app.phone = true;
            app.settings.phone_two_panes = false;
            apply_flags(&mut app, None, Some("playlist-map,folders"));
            app.settings.home.map_layout = crate::settings::MapLayout::Tree;
            app.local_ready = true;
            app.auth = AuthStatus::Connected {
                username: "demo".into(),
            };
            let rows = app.rootlist.clone();
            app.adopt_rootlist_offline(rows);
            let mut time = 0.0;
            let mut tree = phone_frame(&ctx, &mut app, time, vec![]).0;
            for _ in 0..150 {
                time += 1.0 / 60.0;
                tree = phone_frame(&ctx, &mut app, time, vec![]).0;
            }
            let all = buttons(&tree);
            let find = |name: &str| {
                // The map's own nodes, not the Library's rows.
                all.iter()
                    .filter(|(_, rect)| rect.width() < 100.0)
                    .find(|(label, _)| label == name || label.starts_with(&format!("{name}, ")))
                    .map(|(_, rect)| *rect)
            };
            let (Some(folder), Some(inside)) = (find("Focus"), find("Late night focus")) else {
                panic!(
                    "not on the map: {:?}",
                    all.iter().map(|(label, _)| label).collect::<Vec<_>>()
                );
            };
            let along = inside.center() - folder.center();
            let across = egui::vec2(-along.y, along.x).normalized();
            // Out along the line of what Focus holds, past its last
            // playlist, where its colour still reaches over the names.
            let at = (6..24)
                .flat_map(|step| {
                    [0.0, 3.0, -3.0]
                        .map(|off| folder.center() + along * (step as f32 / 4.0) + across * off)
                })
                .find(|at| all.iter().all(|(_, rect)| !rect.expand(6.0).contains(*at)))
                .expect("a bare point of the band");
            assert!(!offered(&tree));
            let touch = |phase| egui::Event::Touch {
                device_id: egui::TouchDeviceId(0),
                id: egui::TouchId(0),
                phase,
                pos: at,
                force: None,
            };
            let button = |pressed| egui::Event::PointerButton {
                pos: at,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: egui::Modifiers::NONE,
            };
            time += 1.0 / 60.0;
            let (_, mut wait) = phone_frame(
                &ctx,
                &mut app,
                time,
                vec![
                    touch(egui::TouchPhase::Start),
                    egui::Event::PointerMoved(at),
                    button(true),
                ],
            );
            let lift = time + 0.8;
            let mut seen = false;
            for _ in 0..60 {
                // A phone draws a frame only when one is asked for, while
                // the finger rests: at once, or after a wait.
                let next = if frames_while_held {
                    time + 1.0 / 60.0
                } else {
                    time + wait.as_secs_f64().max(1.0 / 60.0)
                };
                if next >= lift {
                    break;
                }
                time = next;
                let (tree, asked) = phone_frame(&ctx, &mut app, time, vec![]);
                seen |= offered(&tree);
                wait = asked;
            }
            time = lift;
            seen |= offered(
                &phone_frame(
                    &ctx,
                    &mut app,
                    time,
                    vec![touch(egui::TouchPhase::End), button(false)],
                )
                .0,
            );
            let mut after = false;
            for _ in 0..30 {
                time += 1.0 / 60.0;
                after = offered(&phone_frame(&ctx, &mut app, time, vec![]).0);
            }
            assert!(seen, "frames while held: {frames_while_held}: the band's menu");
            assert!(
                after,
                "frames while held: {frames_while_held}: still open once the finger lifts"
            );
            assert_eq!(app.library_folder, None, "the folder stays shut");
            // Color… is on it too (round 170), and its panel opens inside
            // the screen.
            time += 1.0 / 60.0;
            let tree = phone_frame(&ctx, &mut app, time, vec![]).0;
            let colour = tree
                .nodes
                .iter()
                .find(|(_, node)| node.label() == Some("Color…"))
                .expect("Color… on the band's menu")
                .0;
            time += 1.0 / 60.0;
            phone_frame(
                &ctx,
                &mut app,
                time,
                vec![accessible_action(
                    colour,
                    egui::accesskit::Action::Click,
                    None,
                )],
            );
            for _ in 0..3 {
                time += 1.0 / 60.0;
                phone_frame(&ctx, &mut app, time, vec![]);
            }
            let open = crate::ui::item_colour::open_now(&ctx).expect("the colour panel");
            assert_eq!(open.key, "folder:f1");
            let panel = ctx
                .memory(|memory| memory.area_rect(egui::Id::new("item-colour-panel")))
                .expect("drawn");
            assert!(
                egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(412.0, 915.0))
                    .contains_rect(panel),
                "{panel:?} on the phone's screen"
            );
            app.backend.shutdown();
        }
        crate::ui::phone::panes::TEST_PANES.with(|panes| panes.set(false));
    }

    /// Color… (round 170): a folder's menu offers it whether or not the
    /// tree may change, and a playlist's does, in the Library and on the
    /// map; Liked Songs' does not. It opens a panel beside the row, inside
    /// the window; a colour chosen there shows at once, stays when the panel
    /// closes and goes first among the recent ones; Back to automatic gives
    /// the folder the colour the map gave it before.
    #[cfg(feature = "demo")]
    #[test]
    fn colour_is_offered_for_folders_and_playlists_and_opens_beside_them() {
        use egui::accesskit::{Action as AccessibleAction, Role};
        let (ctx, mut app) = accessible_app("item-colour");
        apply_flags(&mut app, None, Some("folders"));
        assert!(
            !app.folders_editable(),
            "signed out, the tree may not change"
        );
        app.settings.recent_colours = vec!["#3366FF".into(), "#E85AB4".into()];
        let has = |tree: &egui::accesskit::TreeUpdate, label: &str| {
            tree.nodes
                .iter()
                .any(|(_, node)| node.label() == Some(label) || node.value() == Some(label))
        };
        let row = |tree: &egui::accesskit::TreeUpdate, label: &str| {
            let bounds = tree
                .nodes
                .iter()
                .find(|(_, node)| {
                    node.role() == Role::Button
                        && node.label() == Some(label)
                        && node.bounds().is_some_and(|bounds| bounds.x0 < 250.0)
                })
                .unwrap_or_else(|| panic!("missing sidebar row {label}"))
                .1
                .bounds()
                .unwrap();
            egui::Rect::from_min_max(
                egui::pos2(bounds.x0 as f32, bounds.y0 as f32),
                egui::pos2(bounds.x1 as f32, bounds.y1 as f32),
            )
        };
        let escape = || egui::Event::Key {
            key: egui::Key::Escape,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        };
        let click = |app: &mut App, tree: &egui::accesskit::TreeUpdate, label: &str| {
            let node = accessible_node(tree, label, Role::Button);
            accessible_frame(
                &ctx,
                app,
                vec![accessible_action(node, AccessibleAction::Click, None)],
            );
            accessible_frame(&ctx, app, vec![])
        };
        let automatic = crate::ui::playlist_map::folder_colours(&app)["f1"];

        // A folder's menu, signed out: Color… and nothing that changes the
        // tree.
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        let focus = row(&tree, "Focus, folder, expanded");
        accessible_frame(
            &ctx,
            &mut app,
            pointer_click(focus.center(), egui::PointerButton::Secondary),
        );
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        assert!(has(&tree, "Color…"), "the folder's menu");
        assert!(!has(&tree, "Rename"), "the tree may not change");
        let tree = click(&mut app, &tree, "Color…");
        let open = crate::ui::item_colour::open_now(&ctx).expect("the panel");
        assert_eq!(open.key, "folder:f1");
        assert!(has(&tree, "Color of Focus"), "its title");
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        let panel = ctx
            .memory(|memory| memory.area_rect(egui::Id::new("item-colour-panel")))
            .expect("drawn");
        assert!(
            egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 800.0))
                .shrink(7.0)
                .contains_rect(panel),
            "{panel:?} inside the window"
        );
        assert!(
            (panel.top() - focus.bottom()).abs() < 20.0
                && (panel.left() - focus.left()).abs() < 2.0,
            "{panel:?} just below the row {focus:?}"
        );

        // A recent colour, chosen, shows at once, in the Library too.
        click(&mut app, &tree, "Recent color #E85AB4");
        let pink = egui::Color32::from_rgb(0xE8, 0x5A, 0xB4);
        assert_eq!(
            app.settings
                .item_colours
                .get("folder:f1")
                .map(String::as_str),
            Some("#E85AB4")
        );
        assert_eq!(crate::ui::playlist_map::folder_colours(&app)["f1"], pink);
        assert!(
            crate::ui::item_colour::open_now(&ctx).is_some(),
            "still open"
        );
        // Escape keeps it, first among the recent colours.
        accessible_frame(&ctx, &mut app, vec![escape()]);
        accessible_frame(&ctx, &mut app, vec![]);
        assert!(crate::ui::item_colour::open_now(&ctx).is_none(), "closed");
        assert_eq!(app.settings.recent_colours, ["#E85AB4", "#3366FF"]);
        assert_eq!(crate::ui::playlist_map::folder_colours(&app)["f1"], pink);

        // Back to automatic.
        accessible_frame(
            &ctx,
            &mut app,
            pointer_click(focus.center(), egui::PointerButton::Secondary),
        );
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        let tree = click(&mut app, &tree, "Color…");
        let tree = click(&mut app, &tree, "Back to automatic");
        assert!(!has(&tree, "Back to automatic"), "closed");
        assert!(app.settings.item_colours.is_empty());
        assert_eq!(
            crate::ui::playlist_map::folder_colours(&app)["f1"],
            automatic
        );

        // A playlist's menu offers it; Liked Songs' does not.
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        let late = row(&tree, "Late night focus");
        accessible_frame(
            &ctx,
            &mut app,
            pointer_click(late.center(), egui::PointerButton::Secondary),
        );
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        assert!(has(&tree, "Color…"), "the playlist's menu");
        let tree = click(&mut app, &tree, "Color…");
        assert_eq!(
            crate::ui::item_colour::open_now(&ctx).map(|open| open.key),
            Some("spotify:playlist:pl1".to_string())
        );
        let tree = click(&mut app, &tree, "Done");
        assert!(
            crate::ui::item_colour::open_now(&ctx).is_none(),
            "Done closes it"
        );
        let liked = row(&tree, "Liked Songs");
        accessible_frame(
            &ctx,
            &mut app,
            pointer_click(liked.center(), egui::PointerButton::Secondary),
        );
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        assert!(has(&tree, "Play"), "Liked Songs' menu");
        assert!(!has(&tree, "Color…"));
        accessible_frame(&ctx, &mut app, vec![escape()]);

        // On the map, a folder's node and a playlist's.
        apply_flags(&mut app, None, Some("playlist-map"));
        app.settings.home.map_layout = crate::settings::MapLayout::Tree;
        for name in ["Focus", "Late night focus"] {
            let tree = settled_map(&ctx, &mut app, vec![]);
            let at = map_node(&tree, name).expect("on the map").center();
            let right = |pressed| egui::Event::PointerButton {
                pos: at,
                button: egui::PointerButton::Secondary,
                pressed,
                modifiers: egui::Modifiers::NONE,
            };
            accessible_frame(
                &ctx,
                &mut app,
                vec![egui::Event::PointerMoved(at), right(true)],
            );
            accessible_frame(&ctx, &mut app, vec![right(false)]);
            let tree = accessible_frame(&ctx, &mut app, vec![]);
            assert!(has(&tree, "Color…"), "{name}'s menu on the map");
            accessible_frame(&ctx, &mut app, vec![escape()]);
        }
        app.backend.shutdown();
    }

    /// The color panel (round 170): Paste takes `#RGB`, `RGB` and
    /// `#RRGGBBAA`, its alpha let go, and only in the frame after it is
    /// pressed; a panel opened over another closes that one first, putting
    /// its color among the recent ones; one nothing draws, signed out,
    /// closes as Escape would, and one never drawn holds no Escape back.
    #[cfg(feature = "demo")]
    #[test]
    fn the_colour_panel_pastes_short_codes_and_closes_where_it_is_not_drawn() {
        use crate::ui::item_colour::{open, open_now, shown};
        use egui::accesskit::{Action as AccessibleAction, Role, TreeUpdate};
        let (ctx, mut app) = accessible_app("item-colour-paste");
        apply_flags(&mut app, None, Some("folders"));
        let anchor = egui::Rect::from_min_size(egui::pos2(20.0, 200.0), egui::vec2(200.0, 32.0));
        let escape = || egui::Event::Key {
            key: egui::Key::Escape,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        };
        let own = |app: &App, key: &str| app.settings.item_colours.get(key).cloned();
        let press_paste = |app: &mut App, tree: &TreeUpdate| {
            let node = accessible_node(tree, "Paste", Role::Button);
            accessible_frame(
                &ctx,
                app,
                vec![accessible_action(node, AccessibleAction::Click, None)],
            );
        };
        accessible_frame(&ctx, &mut app, vec![]);
        open(&mut app, &ctx, "folder:f1".into(), "Focus".into(), anchor);
        assert!(!shown(&ctx), "not drawn yet");
        accessible_frame(&ctx, &mut app, vec![]);
        assert!(shown(&ctx), "drawn");
        let mut tree = accessible_frame(&ctx, &mut app, vec![]);

        // Short codes, codes without #, and alpha let go.
        for (text, kept) in [
            ("#e85", "#EE8855"),
            ("3a6", "#33AA66"),
            ("#E85AB480", "#E85AB4"),
            ("12345f", "#12345F"),
        ] {
            // The clipboard answers two frames after the press, as eframe's does.
            press_paste(&mut app, &tree);
            accessible_frame(&ctx, &mut app, vec![]);
            accessible_frame(&ctx, &mut app, vec![egui::Event::Paste(text.into())]);
            tree = accessible_frame(&ctx, &mut app, vec![]);
            assert_eq!(own(&app, "folder:f1").as_deref(), Some(kept), "{text}");
        }
        // Nothing that is not a code.
        press_paste(&mut app, &tree);
        accessible_frame(&ctx, &mut app, vec![egui::Event::Paste("#12".into())]);
        tree = accessible_frame(&ctx, &mut app, vec![]);
        assert_eq!(own(&app, "folder:f1").as_deref(), Some("#12345F"));
        // With no answer within a second, a later paste is not the panel's.
        press_paste(&mut app, &tree);
        for _ in 0..90 {
            accessible_frame(&ctx, &mut app, vec![]);
        }
        accessible_frame(&ctx, &mut app, vec![egui::Event::Paste("#000000".into())]);
        accessible_frame(&ctx, &mut app, vec![]);
        assert_eq!(
            own(&app, "folder:f1").as_deref(),
            Some("#12345F"),
            "a later paste"
        );

        // Opened over another, that one closes first, into Recent.
        app.settings.recent_colours.clear();
        open(
            &mut app,
            &ctx,
            "spotify:playlist:pl1".into(),
            "Late night focus".into(),
            anchor,
        );
        accessible_frame(&ctx, &mut app, vec![]);
        assert_eq!(app.settings.recent_colours, ["#12345F"]);
        assert_eq!(
            open_now(&ctx).map(|open| open.key).as_deref(),
            Some("spotify:playlist:pl1")
        );

        // Signed out, nothing draws it: it closes, keeping its colour.
        app.settings
            .item_colours
            .insert("spotify:playlist:pl1".into(), "#3366FF".into());
        let user = app.user.take();
        accessible_frame(&ctx, &mut app, vec![]);
        assert!(open_now(&ctx).is_none(), "closed, signed out");
        app.user = user;
        accessible_frame(&ctx, &mut app, vec![]);
        assert_eq!(app.settings.recent_colours, ["#3366FF", "#12345F"]);

        // Drawn, it takes Escape for itself...
        open(&mut app, &ctx, "folder:f1".into(), "Focus".into(), anchor);
        accessible_frame(&ctx, &mut app, vec![]);
        app.show_devices = true;
        accessible_frame(&ctx, &mut app, vec![escape()]);
        assert!(open_now(&ctx).is_none(), "Escape closes it");
        assert!(app.show_devices, "and only it");
        // ...but one never drawn does not hold it back.
        open(&mut app, &ctx, "folder:f1".into(), "Focus".into(), anchor);
        accessible_frame(&ctx, &mut app, vec![escape()]);
        assert!(!app.show_devices, "Escape reaches the devices");
        app.backend.shutdown();
    }

    /// Paint mode (round 172): the brush over the Library turns it on, its
    /// newest recent color chosen. A press on a folder or a playlist, in
    /// the list and on the map, gives it the paint color and opens, enters
    /// or plays nothing; a second press with the same color gives it back
    /// its automatic color; Automatic paints that. Each press is one step
    /// for Undo. Pane 1's paint mode is its own; Done and Escape end it, an
    /// open color panel taking the first Escape; it is never saved.
    #[cfg(feature = "demo")]
    #[test]
    fn paint_mode_colors_folders_and_playlists_press_by_press() {
        use egui::accesskit::{Action as AccessibleAction, Role, TreeUpdate};
        let (ctx, mut app) = accessible_app("paint-mode");
        apply_flags(&mut app, None, Some("folders"));
        app.settings.recent_colours = vec!["#3366FF".into()];
        assert!(app.paint_in(false).is_none() && app.paint_in(true).is_none());
        let has = |tree: &TreeUpdate, label: &str| {
            tree.nodes
                .iter()
                .any(|(_, node)| node.label() == Some(label) || node.value() == Some(label))
        };
        let row = |tree: &TreeUpdate, label: &str| {
            let bounds = tree
                .nodes
                .iter()
                .find(|(_, node)| {
                    node.role() == Role::Button
                        && node.label() == Some(label)
                        && node.bounds().is_some_and(|bounds| bounds.x0 < 250.0)
                })
                .unwrap_or_else(|| panic!("missing sidebar row {label}"))
                .1
                .bounds()
                .unwrap();
            egui::Rect::from_min_max(
                egui::pos2(bounds.x0 as f32, bounds.y0 as f32),
                egui::pos2(bounds.x1 as f32, bounds.y1 as f32),
            )
        };
        let escape = || egui::Event::Key {
            key: egui::Key::Escape,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        };
        // Let go of it too, as a keyboard does between presses: egui takes
        // a second press of a key still held for a repeat.
        let escape_up = || egui::Event::Key {
            key: egui::Key::Escape,
            physical_key: None,
            pressed: false,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        };
        let click = |app: &mut App, tree: &TreeUpdate, label: &str| {
            let node = accessible_node(tree, label, Role::Button);
            accessible_frame(
                &ctx,
                app,
                vec![accessible_action(node, AccessibleAction::Click, None)],
            );
            accessible_frame(&ctx, app, vec![])
        };
        let press = |app: &mut App, at: egui::Pos2| {
            accessible_frame(&ctx, app, pointer_click(at, egui::PointerButton::Primary));
            accessible_frame(&ctx, app, vec![])
        };
        let own = |app: &App, key: &str| app.settings.item_colours.get(key).cloned();
        let pink = Some("#E85AB4".to_string());

        // The brush turns it on in this pane only.
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        let tree = click(&mut app, &tree, "Paint colors");
        let paint = app.paint_in(false).expect("on in pane 2");
        assert_eq!(
            paint.colour.as_deref(),
            Some("#3366FF"),
            "the newest recent"
        );
        assert_eq!(paint.swatches.len(), 10);
        assert!(app.paint_in(true).is_none(), "pane 1's is its own");
        assert!(has(&tree, "Paint color #E85AB4") && has(&tree, "Done"));
        // Its bar stands along the foot of the pane, the rows above it.
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        let bounds = |label: &str| {
            let bounds = tree
                .nodes
                .iter()
                .find(|(_, node)| node.label() == Some(label))
                .and_then(|(_, node)| node.bounds())
                .unwrap_or_else(|| panic!("{label} drawn"));
            egui::Rect::from_min_max(
                egui::pos2(bounds.x0 as f32, bounds.y0 as f32),
                egui::pos2(bounds.x1 as f32, bounds.y1 as f32),
            )
        };
        let (done, swatch) = (bounds("Done"), bounds("Paint color #3366FF"));
        assert!(
            done.bottom() <= 800.0 && done.top() > 600.0 && done.right() < 330.0,
            "{done:?} at the foot of the pane"
        );
        assert!(swatch.top() > 560.0, "{swatch:?} on the bar");
        let tree = click(&mut app, &tree, "Paint color #E85AB4");
        assert_eq!(app.paint_in(false).unwrap().colour, pink);

        // A press on a folder and on a playlist paints them, and opens,
        // enters and plays nothing, a double press neither.
        let page = app.page().clone();
        let playing = app.playing_context_uri();
        let focus = row(&tree, "Focus, folder, expanded");
        let late = row(&tree, "Late night focus");
        press(&mut app, focus.center());
        assert_eq!(own(&app, "folder:f1"), pink);
        let tree = press(&mut app, late.center());
        assert_eq!(own(&app, "spotify:playlist:pl1"), pink);
        assert_eq!(app.library_folder, None, "the folder is not entered");
        assert_eq!(app.page(), &page, "nothing opened");
        assert_eq!(app.library_pane_page(), None, "nothing opened beside");
        assert!(has(&tree, "Painted: 2"));
        assert_eq!(
            app.settings.recent_colours,
            ["#E85AB4", "#3366FF"],
            "the paint color is a recent one once it paints"
        );
        let tree = press(&mut app, late.center());
        assert_eq!(own(&app, "spotify:playlist:pl1"), None, "pressed again");
        assert!(has(&tree, "Painted: 1"), "it counts what has the color");
        press(&mut app, late.center());
        assert_eq!(own(&app, "spotify:playlist:pl1"), pink, "and again");
        assert_eq!(app.playing_context_uri(), playing, "nothing played");
        assert_eq!(app.page(), &page, "nothing opened");
        assert_eq!(app.library_pane_page(), None, "nothing opened beside");

        // Pressed again with the same color: back to automatic.
        press(&mut app, focus.center());
        assert_eq!(own(&app, "folder:f1"), None);

        // Each press is one step back and forth.
        app.apply(Action::Undo, &ctx);
        assert_eq!(own(&app, "folder:f1"), pink, "undone");
        app.apply(Action::Redo, &ctx);
        assert_eq!(own(&app, "folder:f1"), None, "redone");
        app.apply(Action::Undo, &ctx);
        assert_eq!(own(&app, "folder:f1"), pink);

        // Automatic paints the automatic color back.
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        click(&mut app, &tree, "Automatic");
        assert_eq!(app.paint_in(false).unwrap().colour, None);
        press(&mut app, late.center());
        assert_eq!(own(&app, "spotify:playlist:pl1"), None);

        // On the map in the sidebar, a folder's node and a playlist's.
        app.apply(
            Action::SetPaintColour {
                middle: false,
                colour: Some("#5BC0EB".into()),
            },
            &ctx,
        );
        app.apply(Action::SetLibraryMap(true), &ctx);
        let tree = settled_map(&ctx, &mut app, vec![]);
        assert!(app.paint_in(false).is_some(), "still on with the map");
        let side = |tree: &TreeUpdate, name: &str| {
            tree.nodes
                .iter()
                .find_map(|(_, node)| {
                    let bounds = node.bounds()?;
                    let label = node.label()?;
                    (node.role() == Role::Button
                        && (label == name || label.starts_with(&format!("{name}, ")))
                        && bounds.x1 < 520.0
                        && bounds.y0 > 200.0
                        && bounds.y1 < 700.0)
                        .then(|| {
                            egui::pos2(
                                ((bounds.x0 + bounds.x1) / 2.0) as f32,
                                ((bounds.y0 + bounds.y1) / 2.0) as f32,
                            )
                        })
                })
                .unwrap_or_else(|| panic!("{name} on the sidebar's map"))
        };
        let blue = Some("#5BC0EB".to_string());
        let (folder, playlist) = (side(&tree, "Focus"), side(&tree, "Late night focus"));
        press(&mut app, folder);
        assert_eq!(own(&app, "folder:f1"), blue, "the folder's node");
        press(&mut app, playlist);
        assert_eq!(
            own(&app, "spotify:playlist:pl1"),
            blue,
            "the playlist's node"
        );
        assert_eq!(app.library_folder, None, "the folder is not entered");
        assert_eq!(app.page(), &page, "nothing opened");
        assert_eq!(app.library_pane_page(), None, "nothing opened beside");
        app.apply(Action::SetLibraryMap(false), &ctx);

        // Pane 1's paint mode is its own: Done in pane 2 leaves it on.
        app.open(Page::Library);
        app.apply(
            Action::SetPaint {
                middle: true,
                on: true,
            },
            &ctx,
        );
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        let done = tree
            .nodes
            .iter()
            .find(|(_, node)| {
                node.role() == Role::Button
                    && node.label() == Some("Done")
                    && node.bounds().is_some_and(|bounds| bounds.x1 < 330.0)
            })
            .expect("pane 2's Done")
            .0;
        accessible_frame(
            &ctx,
            &mut app,
            vec![accessible_action(done, AccessibleAction::Click, None)],
        );
        accessible_frame(&ctx, &mut app, vec![]);
        assert!(app.paint_in(false).is_none(), "Done ends it");
        assert!(app.paint_in(true).is_some(), "pane 1's stays");
        app.open(page.clone());
        accessible_frame(&ctx, &mut app, vec![]);
        assert!(
            app.paint_in(true).is_none(),
            "it ends as pane 1 leaves the Library"
        );

        // Escape ends it, once the color panel it opened has closed.
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        let tree = click(&mut app, &tree, "Paint colors");
        assert!(app.paint_in(false).is_some());
        let tree = click(&mut app, &tree, "More colors…");
        let open = crate::ui::item_colour::open_now(&ctx).expect("the color panel");
        assert_eq!(open.paint, Some(false), "for the paint color");
        assert!(has(&tree, "Paint color"), "its title");
        accessible_frame(&ctx, &mut app, vec![escape(), escape_up()]);
        accessible_frame(&ctx, &mut app, vec![]);
        assert!(
            crate::ui::item_colour::open_now(&ctx).is_none(),
            "the panel"
        );
        assert!(app.paint_in(false).is_some(), "paint mode stays");
        accessible_frame(&ctx, &mut app, vec![escape(), escape_up()]);
        accessible_frame(&ctx, &mut app, vec![]);
        assert!(app.paint_in(false).is_none(), "Escape ends it");
        // Back to rows that open what is pressed.
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        press(&mut app, row(&tree, "Late night focus").center());
        let opened = Page::Playlist("pl1".into());
        assert!(
            app.page() == &opened || app.library_pane_page() == Some(&opened),
            "opens again"
        );

        // Never saved: the settings know nothing of it.
        app.apply(
            Action::SetPaint {
                middle: false,
                on: true,
            },
            &ctx,
        );
        let saved = serde_json::to_string(&app.settings).unwrap();
        assert!(!saved.contains("paint"), "{saved}");
        app.backend.shutdown();
    }

    /// Paint mode, after review (round 172): a drag across More colors…'s
    /// square changes the paint color as it goes and puts only the last
    /// on the bar; a row dragged from elsewhere lands nowhere in a pane
    /// that paints; Escape in a text box is the box's; a pane that stops
    /// showing the Library ends its paint mode.
    #[cfg(feature = "demo")]
    #[test]
    fn paint_mode_puts_one_color_on_its_bar_and_keeps_to_its_pane() {
        use egui::accesskit::{Action as AccessibleAction, Role, TreeUpdate};
        let (ctx, mut app) = accessible_app("paint-review");
        apply_flags(&mut app, None, Some("folders"));
        // Folders that can change, so a row let go over one goes in.
        app.local_ready = true;
        app.auth = AuthStatus::Connected {
            username: "demo".into(),
        };
        let rows = app.rootlist.clone();
        app.adopt_rootlist_offline(rows);
        assert!(app.folders_editable());
        let find = |tree: &TreeUpdate, label: &str, side: bool| {
            let bounds = tree
                .nodes
                .iter()
                .find(|(_, node)| {
                    node.label() == Some(label)
                        && node
                            .bounds()
                            .is_some_and(|bounds| !side || bounds.x0 < 250.0)
                })
                .and_then(|(_, node)| node.bounds())
                .unwrap_or_else(|| panic!("{label} drawn"));
            egui::Rect::from_min_max(
                egui::pos2(bounds.x0 as f32, bounds.y0 as f32),
                egui::pos2(bounds.x1 as f32, bounds.y1 as f32),
            )
        };
        let escape = || egui::Event::Key {
            key: egui::Key::Escape,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        };
        // Let go of it too, as a keyboard does between presses: egui takes
        // a second press of a key still held for a repeat.
        let escape_up = || egui::Event::Key {
            key: egui::Key::Escape,
            physical_key: None,
            pressed: false,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        };
        let button = |pos: egui::Pos2, pressed: bool| egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        let paint = |app: &App| app.paint_in(false).cloned().expect("paint mode on");
        app.apply(
            Action::SetPaint {
                middle: false,
                on: true,
            },
            &ctx,
        );
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        let before = paint(&app).swatches;

        // A drag across the square: the color follows it, the bar waits.
        let more = accessible_node(&tree, "More colors…", Role::Button);
        accessible_frame(
            &ctx,
            &mut app,
            vec![accessible_action(more, AccessibleAction::Click, None)],
        );
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        let square = find(&tree, "Saturation and brightness", false);
        let mut at = square.left_top() + egui::vec2(10.0, 10.0);
        accessible_frame(
            &ctx,
            &mut app,
            vec![egui::Event::PointerMoved(at), button(at, true)],
        );
        let mut passed = std::collections::BTreeSet::new();
        for _ in 0..6 {
            at += egui::vec2(30.0, 18.0);
            accessible_frame(&ctx, &mut app, vec![egui::Event::PointerMoved(at)]);
            passed.insert(paint(&app).colour);
        }
        accessible_frame(&ctx, &mut app, vec![button(at, false)]);
        accessible_frame(&ctx, &mut app, vec![]);
        assert!(passed.len() > 3, "the color follows the drag: {passed:?}");
        assert_eq!(paint(&app).swatches, before, "nothing joins the bar yet");
        let chosen = paint(&app).colour.expect("a color");
        accessible_frame(&ctx, &mut app, vec![escape(), escape_up()]);
        accessible_frame(&ctx, &mut app, vec![]);
        assert!(crate::ui::item_colour::open_now(&ctx).is_none());
        assert!(app.paint_in(false).is_some(), "the panel took Escape");
        let swatches = paint(&app).swatches;
        assert_eq!(swatches[0], chosen, "the last color joins the bar");
        assert_eq!(swatches[1..], before[..9], "and only it");

        // A row dragged from elsewhere doesn't land in a pane that paints;
        // with paint mode off, it lands.
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        let weekend = find(&tree, "Weekend, folder, collapsed", true).center();
        let drop = |app: &mut App| {
            egui::DragAndDrop::set_payload(
                &ctx,
                DragEntry {
                    uri: "spotify:playlist:pl4".into(),
                    title: "Release Radar".into(),
                    image: None,
                },
            );
            accessible_frame(&ctx, app, vec![egui::Event::PointerMoved(weekend)]);
            accessible_frame(&ctx, app, vec![button(weekend, false)]);
            accessible_frame(&ctx, app, vec![]);
            egui::DragAndDrop::clear_payload(&ctx);
        };
        let rows = app.rootlist.clone();
        drop(&mut app);
        assert_eq!(app.rootlist, rows, "nothing moved while painting");
        assert!(app.paint_in(false).is_some());
        app.apply(
            Action::SetPaint {
                middle: false,
                on: false,
            },
            &ctx,
        );
        drop(&mut app);
        assert_ne!(app.rootlist, rows, "with paint mode off, it lands");
        app.apply(
            Action::SetPaint {
                middle: false,
                on: true,
            },
            &ctx,
        );

        // Escape in a text box is the box's.
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        let search = accessible_node(&tree, "Search Your Library", Role::Button);
        accessible_frame(
            &ctx,
            &mut app,
            vec![accessible_action(search, AccessibleAction::Click, None)],
        );
        accessible_frame(&ctx, &mut app, vec![]);
        assert!(ctx.text_edit_focused(), "the Library's search has the keys");
        accessible_frame(&ctx, &mut app, vec![escape()]);
        accessible_frame(&ctx, &mut app, vec![]);
        assert!(app.paint_in(false).is_some(), "Escape left the box");
        assert!(!ctx.text_edit_focused());
        // Held a little long: its repeats don't end painting.
        accessible_frame(&ctx, &mut app, vec![escape()]);
        accessible_frame(&ctx, &mut app, vec![escape()]);
        assert!(app.paint_in(false).is_some(), "a held Escape's repeats");
        accessible_frame(&ctx, &mut app, vec![escape_up()]);
        accessible_frame(&ctx, &mut app, vec![escape(), escape_up()]);
        accessible_frame(&ctx, &mut app, vec![]);
        assert!(app.paint_in(false).is_none(), "then ends paint mode");

        // A pane that stops showing the Library ends its paint mode; the
        // other keeps its own.
        app.open(Page::Library);
        for middle in [false, true] {
            app.apply(Action::SetPaint { middle, on: true }, &ctx);
        }
        accessible_frame(&ctx, &mut app, vec![]);
        assert!(app.paint_in(false).is_some() && app.paint_in(true).is_some());
        app.apply(Action::SwapLibraryPage, &ctx);
        assert_ne!(app.page(), &Page::Library);
        assert!(app.paint_in(true).is_none(), "pane 1's Library went");
        assert!(app.paint_in(false).is_some(), "pane 2's stays");
        app.apply(Action::SwapLibraryPage, &ctx);
        assert_eq!(app.page(), &Page::Library);
        assert!(app.library_pane_page().is_some());
        assert!(app.paint_in(false).is_none(), "pane 2's Library went");
        assert!(
            app.paint_in(true).is_none(),
            "and pane 1's doesn't come back"
        );
        app.backend.shutdown();
    }

    /// Paint mode's bar takes a row of its own at the foot of the Library
    /// (round 174): the Library's own buttons above keep their places, the
    /// rows or the map get only the room between them and the bar, and
    /// nothing of the map's is drawn over the bar, in a short window and a
    /// narrow pane too, in either pane. Off again, all is as before.
    #[cfg(feature = "demo")]
    #[test]
    fn paint_bar_takes_a_row_of_its_own_and_hides_nothing() {
        use egui::accesskit::{Role, TreeUpdate};
        let (ctx, mut app) = accessible_app("paint-layout");
        apply_flags(&mut app, None, Some("folders"));
        let frame = |ctx: &egui::Context, app: &mut App, size: egui::Vec2| -> TreeUpdate {
            let mut last = None;
            for _ in 0..4 {
                let mut output = ctx.run_ui(
                    egui::RawInput {
                        screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
                        ..Default::default()
                    },
                    |ui| app.frame_ui(ui),
                );
                output.textures_delta.clear();
                last = output.platform_output.accesskit_update;
            }
            last.expect("screen-reader tree")
        };
        let rect_of = |bounds: egui::accesskit::Rect| {
            egui::Rect::from_min_max(
                egui::pos2(bounds.x0 as f32, bounds.y0 as f32),
                egui::pos2(bounds.x1 as f32, bounds.y1 as f32),
            )
        };
        let buttons = |tree: &TreeUpdate, within: egui::Rect| -> Vec<(String, egui::Rect)> {
            tree.nodes
                .iter()
                .filter(|(_, node)| node.role() == Role::Button)
                .filter_map(|(_, node)| {
                    let rect = rect_of(node.bounds()?);
                    within
                        .contains(rect.center())
                        .then(|| (node.label().unwrap_or_default().to_owned(), rect))
                })
                .collect()
        };
        let body = |ctx: &egui::Context, middle: bool| {
            ctx.data(|data| data.get_temp::<egui::Rect>(egui::Id::new(("library-body-rect", middle))))
                .expect("the Library drew its body")
        };
        let bar = |ctx: &egui::Context, middle: bool| {
            ctx.data(|data| data.get_temp::<egui::Rect>(egui::Id::new(("paint-bar-rect", middle))))
                .expect("the paint bar drew")
        };
        let sizes = [
            egui::vec2(1280.0, 800.0),
            egui::vec2(1000.0, 560.0),
            egui::vec2(820.0, 440.0),
        ];
        let views: [(&str, bool, bool); 4] = [
            ("list", false, false),
            ("grid", true, false),
            ("tree map", false, true),
            ("circles map", false, true),
        ];
        for middle in [false, true] {
            if middle {
                app.open(Page::Library);
            }
            for (view, grid, map) in views {
                app.settings.sidebar_grid = grid;
                app.settings.sidebar_map = map;
                app.settings.home.playlist_map = false;
                let layout = if view == "circles map" {
                    crate::settings::MapLayout::Circles
                } else {
                    crate::settings::MapLayout::Tree
                };
                app.settings.home.map_layout = layout;
                app.settings.home.sidebar_map_layout = Some(layout);
                for width in [230.0, 380.0] {
                    app.settings.sidebar_width = width;
                    app.settings.sidebar_map_width = width;
                    for size in sizes {
                        let case = format!("{view}, pane {}, {width} wide, {size:?}", if middle { 1 } else { 2 });
                        app.apply(Action::SetPaint { middle, on: false }, &ctx);
                        let before = frame(&ctx, &mut app, size);
                        let pane = body(&ctx, middle);
                        let header = egui::Rect::from_min_max(
                            egui::pos2(pane.left(), 0.0),
                            egui::pos2(pane.right(), pane.top()),
                        );
                        // Wholly above the body: a map node cut at its
                        // top edge is the map's, not the header's.
                        // and the map's nodes (all named as they are in
                        // the body, the root "Library") pass in and out of
                        // view as it eases.
                        let mut nodes: std::collections::HashSet<String> =
                            buttons(&before, pane).into_iter().map(|(label, _)| label).collect();
                        if map {
                            nodes.insert("Library".to_owned());
                        }
                        let above: Vec<_> = buttons(&before, header)
                            .into_iter()
                            .filter(|(label, at)| at.bottom() < pane.top() - 1.0 && !nodes.contains(label))
                            .collect();
                        assert!(
                            above.iter().any(|(label, _)| label == "Paint colors"),
                            "{case}: the brush over the Library: {above:?}"
                        );
                        app.apply(Action::SetPaint { middle, on: true }, &ctx);
                        let during = frame(&ctx, &mut app, size);
                        let rest = body(&ctx, middle);
                        let foot = bar(&ctx, middle);
                        assert_eq!(rest.top(), pane.top(), "{case}: the rows start where they did");
                        assert!(rest.bottom() <= foot.top(), "{case}: {rest:?} stops above {foot:?}");
                        assert!(foot.bottom() <= size.y + 0.5, "{case}: the bar is in the window");
                        assert!(
                            foot.height() <= crate::ui::item_colour::bar_room(pane.height()) + 1.0,
                            "{case}: room left for the rows"
                        );
                        for (label, rect) in &above {
                            let now = buttons(&during, rect.expand(0.5));
                            assert!(
                                now.iter().any(|(again, at)| again == label && (at.min - rect.min).length() < 0.5),
                                "{case}: {label:?} kept its place at {rect:?}: {now:?}; above {:?}; rest {rest:?}, foot {foot:?}, body before {pane:?}",
                                buttons(&during, egui::Rect::EVERYTHING)
                                    .into_iter()
                                    .filter(|(again, _)| again == label)
                                    .collect::<Vec<_>>()
                            );
                        }
                        // On the map nothing scrolls: it gives way to the
                        // bar, its choices still under it, down to its
                        // smallest. (Nodes outside its view are cut at its
                        // edge, drawing and clicks alike.)
                        if map {
                            let drawn = ctx
                                .data(|data| data.get_temp::<egui::Rect>(egui::Id::new(("side-map-rect", middle))))
                                .expect("the map drew");
                            let choices = ctx
                                .data(|data| data.get_temp::<f32>(egui::Id::new("sidebar-map-choices-height")))
                                .unwrap_or(36.0);
                            assert!(drawn.top() >= rest.top() - 0.5, "{case}: map {drawn:?} in {rest:?}");
                            assert!(
                                drawn.bottom() + choices <= rest.bottom() + 0.5 || drawn.height() <= 48.5,
                                "{case}: map {drawn:?} and its choices ({choices}) above the bar, in {rest:?}"
                            );
                        }
                        app.apply(Action::SetPaint { middle, on: false }, &ctx);
                        let after = frame(&ctx, &mut app, size);
                        assert_eq!(body(&ctx, middle), pane, "{case}: off again, as before");
                        for (label, rect) in &above {
                            assert!(
                                buttons(&after, rect.expand(0.5))
                                    .iter()
                                    .any(|(again, at)| again == label && (at.min - rect.min).length() < 0.5),
                                "{case}: {label:?} back at {rect:?} with paint off"
                            );
                        }
                    }
                }
            }
        }
        app.backend.shutdown();
    }

    /// The map's playlists and folders can be squares, or squares with
    /// rounded corners, rather than circles (round 167): then none of them
    /// is painted as a circle. Circles stay the default.
    #[cfg(feature = "demo")]
    #[test]
    fn the_maps_nodes_can_be_square() {
        use crate::settings::{MapNodeShape, Settings};
        let older: Settings = serde_json::from_str("{}").unwrap();
        assert_eq!(older.home.map_node_shape, MapNodeShape::Circle);
        let saved: Settings =
            serde_json::from_str(r#"{"home":{"map_node_shape":"rounded"}}"#).unwrap();
        assert_eq!(saved.home.map_node_shape, MapNodeShape::Rounded);
        let again: Settings = serde_json::from_str(&serde_json::to_string(&saved).unwrap()).unwrap();
        assert_eq!(again.home.map_node_shape, MapNodeShape::Rounded);

        let (ctx, mut app) = accessible_app("map-square");
        apply_flags(&mut app, None, Some("playlist-map,folders"));
        app.settings.home.map_layout = crate::settings::MapLayout::Tree;
        // How many nodes have a circle of their own size round them.
        let round = |app: &mut App| {
            let tree = settled_map(&ctx, app, vec![]);
            let nodes = map_nodes(&tree);
            let circles = painted_circles(&ctx, app);
            nodes
                .iter()
                .filter(|(_, rect)| {
                    rect.width() > 6.0
                        && circles.iter().any(|(centre, radius)| {
                            centre.distance(rect.center()) < 0.75
                                && (radius - rect.width() / 2.0).abs() < 3.0
                        })
                })
                .count()
        };
        assert!(round(&mut app) > 0, "circles at first");
        for shape in [MapNodeShape::Square, MapNodeShape::Rounded] {
            app.settings.home.map_node_shape = shape;
            assert_eq!(round(&mut app), 0, "{shape:?}");
        }
        app.backend.shutdown();
    }

    /// The circles one frame paints, as centre and radius, read from what
    /// it hands to be drawn.
    #[cfg(feature = "demo")]
    fn painted_circles(ctx: &egui::Context, app: &mut App) -> Vec<(egui::Pos2, f32)> {
        fn gather(shape: &egui::Shape, circles: &mut Vec<(egui::Pos2, f32)>) {
            match shape {
                egui::Shape::Circle(circle) => circles.push((circle.center, circle.radius)),
                egui::Shape::Vec(shapes) => {
                    for shape in shapes {
                        gather(shape, circles);
                    }
                }
                _ => {}
            }
        }
        let mut output = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(1280.0, 800.0),
                )),
                ..Default::default()
            },
            |ui| app.frame_ui(ui),
        );
        output.textures_delta.clear();
        let mut circles = Vec::new();
        for clipped in &output.shapes {
            gather(&clipped.shape, &mut circles);
        }
        circles
    }

    /// The filled shapes one frame paints in a plain colour, with no
    /// picture or letters on them: the folders' bands behind the map.
    #[cfg(feature = "demo")]
    fn painted_fills(ctx: &egui::Context, app: &mut App) -> usize {
        fn gather(shape: &egui::Shape, fills: &mut usize) {
            match shape {
                egui::Shape::Mesh(mesh) => {
                    if mesh.texture_id == egui::TextureId::default()
                        && mesh.vertices.len() >= 6
                        && mesh.vertices.iter().all(|vertex| vertex.uv == egui::epaint::WHITE_UV)
                    {
                        *fills += 1;
                    }
                }
                egui::Shape::Vec(shapes) => {
                    for shape in shapes {
                        gather(shape, fills);
                    }
                }
                _ => {}
            }
        }
        let mut output = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(1280.0, 800.0),
                )),
                ..Default::default()
            },
            |ui| app.frame_ui(ui),
        );
        output.textures_delta.clear();
        let mut fills = 0;
        for clipped in &output.shapes {
            gather(&clipped.shape, &mut fills);
        }
        fills
    }

    /// Folder colours behind the map are their own choice: off, the tree
    /// keeps its colours and no folder's slice is filled in. The tree lays
    /// what folders hold out in the Library's order, so its sort is chosen
    /// above the map too, and not when they are packed.
    #[cfg(feature = "demo")]
    #[test]
    fn the_maps_backgrounds_and_sort_are_choices_of_their_own() {
        use egui::accesskit::Role;
        let (ctx, mut app) = accessible_app("map-backgrounds-sort");
        apply_flags(&mut app, None, Some("playlist-map,big-library"));
        app.settings.home.map_layout = crate::settings::MapLayout::Tree;
        assert!(app.settings.home.map_folder_backgrounds && app.settings.home.map_loose_branch);
        assert_eq!(app.settings.home.map_leaves, crate::settings::MapLeaves::Line);
        let tree = settled_map(&ctx, &mut app, vec![]);
        let sorts = |tree: &egui::accesskit::TreeUpdate| {
            tree.nodes
                .iter()
                .filter(|(_, node)| {
                    node.label() == Some("Recently played") && node.role() == Role::Button
                })
                .count()
        };
        assert_eq!(sorts(&tree), 2, "above the list and above the map");
        let with = painted_fills(&ctx, &mut app);
        assert!(with >= 10, "{with} bands");
        app.settings.home.map_folder_backgrounds = false;
        settled_map(&ctx, &mut app, vec![]);
        let without = painted_fills(&ctx, &mut app);
        assert!(without + 10 <= with, "{without} fills left of {with}");
        assert!(!painted_circles(&ctx, &mut app).is_empty());

        app.settings.home.map_leaves = crate::settings::MapLeaves::Clump;
        let tree = settled_map(&ctx, &mut app, vec![]);
        assert_eq!(sorts(&tree), 1, "only above the list");
        app.backend.shutdown();
    }

    /// The box behind what is in no folder, as the map draws it, is a wedge
    /// as the folders beside it are: from the ring they start on, an even
    /// gap from each of its nearest neighbours, its name on it, and what it
    /// holds inside it; with one, a few or many loose, laid out each way,
    /// near the centre or not.
    #[test]
    #[cfg(feature = "demo")]
    fn the_box_of_what_is_in_no_folder_lines_up_with_the_folders() {
        use crate::player::RootlistEntry;
        use crate::settings::MapLeaves;
        let (ctx, mut app) = accessible_app("map-loose-box");
        apply_flags(&mut app, None, Some("playlist-map,big-library"));
        app.settings.home.map_layout = crate::settings::MapLayout::Tree;
        app.settings.home.map_loose_box = true;
        let full = app.rootlist.clone();
        let playlists = app.library.playlists.get().cloned().unwrap_or_default();
        let folded = full
            .iter()
            .rposition(|entry| matches!(entry, RootlistEntry::FolderEnd))
            .expect("a folder");
        for loose in [1, 5, 60] {
            app.rootlist = full[..=folded + loose].to_vec();
            let kept: std::collections::HashSet<String> = app
                .rootlist
                .iter()
                .filter_map(|entry| match entry {
                    RootlistEntry::Playlist(uri) => Some(uri.clone()),
                    _ => None,
                })
                .collect();
            app.library.playlists = Loadable::Loaded(
                playlists
                    .iter()
                    .filter(|playlist| kept.contains(&playlist.uri))
                    .cloned()
                    .collect(),
            );
            for leaves in [MapLeaves::Line, MapLeaves::Grid, MapLeaves::Clump] {
                for near in [false, true] {
                    let case = format!("{loose} loose, {leaves:?}, near {near}");
                    app.settings.home.map_leaves = leaves;
                    app.settings.home.map_loose_near = near;
                    settled_map(&ctx, &mut app, vec![]);
                    let boxes = app.playlist_map.boxes.clone();
                    // One box, on the root's branch: what is loose inside a
                    // folder takes that folder's colour instead.
                    assert_eq!(boxes.len(), 1, "{case}");
                    let (_, wedge, beside) = &boxes[0];
                    assert!(beside.len() >= 2, "{case}: {} folders beside", beside.len());
                    let ring = beside
                        .iter()
                        .map(|wedge| wedge.inner)
                        .fold(f32::MAX, f32::min);
                    assert!(
                        wedge.inner <= ring + 0.5,
                        "{case}: from {} not {ring}",
                        wedge.inner
                    );
                    if !near {
                        assert!(
                            (wedge.inner - ring).abs() < 0.5,
                            "{case}: from {} not {ring}",
                            wedge.inner
                        );
                    }
                    assert!(wedge.outer > wedge.inner && wedge.to > wedge.from, "{case}");
                    // The gap from each of its nearest neighbours that the
                    // folders keep from each other, and even where it has
                    // one on either side; where they meet edge to edge, it
                    // meets them so too.
                    let towards = (wedge.from + wedge.to) / 2.0;
                    let off = |angle: f32| {
                        (angle - towards + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU)
                            - std::f32::consts::PI
                    };
                    let (from, to) = (off(wedge.from), off(wedge.to));
                    let mut around: Vec<(f32, f32)> = beside
                        .iter()
                        .map(|other| {
                            let middle = off((other.from + other.to) / 2.0);
                            let half = (other.to - other.from) / 2.0;
                            (middle - half, middle + half)
                        })
                        .collect();
                    around.sort_by(|a, b| a.0.total_cmp(&b.0));
                    let gaps: Vec<f32> = around
                        .windows(2)
                        .map(|pair| pair[1].0 - pair[0].1)
                        .collect();
                    let least = gaps.iter().copied().fold(0.0f32, f32::min);
                    let most = gaps
                        .iter()
                        .copied()
                        .filter(|gap| *gap < 1.0)
                        .fold(0.0f32, f32::max);
                    // A neighbour is a folder near its edge: across the
                    // open part of the fan there is none.
                    let left = around
                        .iter()
                        .filter(|(a, b)| a + b < 0.0)
                        .map(|w| from - w.1)
                        .reduce(f32::min)
                        .filter(|gap| *gap < 0.3);
                    let right = around
                        .iter()
                        .filter(|(a, b)| a + b > 0.0)
                        .map(|w| w.0 - to)
                        .reduce(f32::min)
                        .filter(|gap| *gap < 0.3);
                    assert!(
                        left.is_some() || right.is_some(),
                        "{case}: alone among {around:?}"
                    );
                    for side in [left, right].into_iter().flatten() {
                        assert!(
                            side >= least - 0.01 && side <= most + 0.01,
                            "{case}: a gap of {side}, folders keep {least} to {most}"
                        );
                    }
                    if let (Some(left), Some(right)) = (left, right) {
                        assert!(
                            (left - right).abs() < 0.01,
                            "{case}: gaps {left} and {right}"
                        );
                    }
                }
            }
        }
        // Its name on it, as the folders have theirs.
        let texts = painted_texts(&ctx, &mut app);
        assert!(texts.iter().any(|text| text == "Uncategorized"), "{texts:?}");
        app.settings.home.map_loose_box = false;
        settled_map(&ctx, &mut app, vec![]);
        assert!(app.playlist_map.boxes.is_empty());
        assert!(
            !painted_texts(&ctx, &mut app)
                .iter()
                .any(|text| text == "Uncategorized")
        );
        app.backend.shutdown();
    }

    /// Not a test: writes the triangles of the demo map with its box, for
    /// a look by eye, to the folder `MAP_DUMP` names.
    /// Pictures of the window without opening one: run on its own with
    /// `SHOT_DUMP` set, it draws the demo playing with the waveform seek
    /// bar, the visualizer and the Queue open, in each look, at 100% and
    /// 150%, and writes each frame's triangles and textures there for a
    /// script to paint.
    #[test]
    #[ignore]
    #[cfg(feature = "demo")]
    fn dump_the_window_for_pictures() {
        let Some(dir) = std::env::var_os("SHOT_DUMP") else {
            return;
        };
        let dir = std::path::PathBuf::from(dir);
        for (look, look_name) in [
            (crate::settings::VisWithWave::Fade, "fade"),
            (crate::settings::VisWithWave::Strip, "strip"),
        ] {
            // Her zoom, 0.8, at 100% and 150% display scaling.
            for (scale, ppp) in [(100, 0.8_f32), (150, 1.2)] {
                let (ctx, mut app) = accessible_app("window-pictures");
                ctx.set_pixels_per_point(ppp);
                apply_flags(&mut app, None, Some("player-bar-both,queue,light"));
                app.settings.player_bar_height = 150.0;
                app.settings.player_bar_vis = crate::settings::PlayerBarVis::Both;
                app.settings.vis_with_wave = look;
                app.settings.waveform_seek = true;
                if let Some(now) = app.now_playing() {
                    let recorder = &app.winamp.tap.wave;
                    recorder.set_on(true);
                    recorder.mark(crate::waveform::Mark::Track {
                        uri: now.uri.clone(),
                        duration_ms: now.duration_ms,
                    });
                    recorder.mark(crate::waveform::Mark::At { position_ms: 0 });
                    let sound = demo_sound();
                    for _ in 0..240 {
                        recorder.record(&sound, 1.0);
                    }
                }
                let name = format!("{look_name}-{scale}");
                dump_frames(&ctx, &mut app, &dir, &name, ppp, egui::vec2(1600.0, 900.0));
                app.backend.shutdown();
            }
        }
    }

    /// Not a test: the player bar for the visualizer ideas sheet, dark, the
    /// demo playing with the waveform seek bar, at her window (1920 by 1040
    /// pixels at zoom 0.8) and a small one (1000 by 640 pixels), with no
    /// visualizer (`bare`) and with the seek bar moving (`strip`).
    #[test]
    #[ignore]
    #[cfg(feature = "demo")]
    fn dump_the_player_bar_for_ideas() {
        let Some(dir) = std::env::var_os("SHOT_DUMP") else {
            return;
        };
        let dir = std::path::PathBuf::from(dir);
        let ppp = 0.8_f32;
        for (size_name, pixels) in [
            ("her", egui::vec2(1920.0, 1040.0)),
            ("small", egui::vec2(1000.0, 640.0)),
        ] {
            for (look, strip) in [("bare", false), ("strip", true)] {
                let (ctx, mut app) = accessible_app("bar-ideas");
                ctx.set_pixels_per_point(ppp);
                apply_flags(&mut app, Some("home"), None);
                app.show_queue_panel = false;
                app.show_lyrics_panel = false;
                app.show_friends_panel = false;
                app.settings.waveform_seek = true;
                app.settings.player_bar_vis = if strip {
                    crate::settings::PlayerBarVis::Both
                } else {
                    crate::settings::PlayerBarVis::Off
                };
                app.settings.vis_with_wave = crate::settings::VisWithWave::Strip;
                if let Some(now) = app.now_playing() {
                    let recorder = &app.winamp.tap.wave;
                    recorder.set_on(true);
                    recorder.mark(crate::waveform::Mark::Track {
                        uri: now.uri.clone(),
                        duration_ms: now.duration_ms,
                    });
                    recorder.mark(crate::waveform::Mark::At { position_ms: 0 });
                    let sound = demo_sound();
                    for _ in 0..240 {
                        recorder.record(&sound, 1.0);
                    }
                }
                let name = format!("bar-{size_name}-{look}");
                dump_frames(&ctx, &mut app, &dir, &name, ppp, pixels / ppp);
                app.backend.shutdown();
            }
        }
    }

    /// Not a test: the player bar as it looks with the usual settings
    /// (height 150, both visualizers moving, the waveform seek bar with fade
    /// or strip), at a large window and at the narrowest, for before and
    /// after pictures. Needs SHOT_DUMP.
    #[test]
    #[ignore]
    #[cfg(feature = "demo")]
    fn dump_the_play_bar_as_used() {
        let Some(dir) = std::env::var_os("SHOT_DUMP") else {
            return;
        };
        let dir = std::path::PathBuf::from(dir);
        let ppp = 0.8_f32;
        // The last, round 177's choice: the small waveform at the right.
        for (size_name, pixels, choices) in [
            ("her", egui::vec2(1920.0, 1040.0), false),
            ("narrow", egui::vec2(500.0, 640.0), false),
            ("her-choices", egui::vec2(1920.0, 1040.0), true),
        ] {
            for look in ["fade", "strip"] {
                let (ctx, mut app) = accessible_app("bar-as-used");
                ctx.set_pixels_per_point(ppp);
                apply_flags(&mut app, Some("home"), Some("player-bar-both"));
                if choices {
                    app.settings.waveform_place = crate::settings::WaveformPlace::Right;
                }
                app.show_queue_panel = false;
                app.show_lyrics_panel = false;
                app.show_friends_panel = false;
                app.settings.player_bar_height = 150.0;
                app.settings.waveform_seek = true;
                app.settings.vis_with_wave = if look == "fade" {
                    crate::settings::VisWithWave::Fade
                } else {
                    crate::settings::VisWithWave::Strip
                };
                if let Some(now) = app.now_playing() {
                    let recorder = &app.winamp.tap.wave;
                    recorder.set_on(true);
                    recorder.mark(crate::waveform::Mark::Track {
                        uri: now.uri.clone(),
                        duration_ms: now.duration_ms,
                    });
                    recorder.mark(crate::waveform::Mark::At { position_ms: 0 });
                    let sound = demo_sound();
                    for _ in 0..240 {
                        recorder.record(&sound, 1.0);
                    }
                }
                let name = format!("used-{size_name}-{look}");
                dump_frames(&ctx, &mut app, &dir, &name, ppp, pixels / ppp);
                app.backend.shutdown();
            }
        }
    }

    /// Not a test: frames of the computer's bar arranged (round 179), at
    /// her window: as it came, in arrange mode, and rearranged (the heart
    /// hidden, the play buttons moved after the seek bar, the mute button
    /// dropped where it is). Needs SHOT_DUMP.
    #[test]
    #[ignore]
    #[cfg(feature = "demo")]
    fn dump_the_arranged_bar() {
        use crate::settings::{BarItem, BarSlot, bar_default};
        let Some(dir) = std::env::var_os("SHOT_DUMP") else {
            return;
        };
        let dir = std::path::PathBuf::from(dir);
        let ppp = 0.8_f32;
        for name in ["arranged-default", "arranged-mode", "arranged-moved"] {
            let (ctx, mut app) = accessible_app("bar-arranged");
            ctx.set_pixels_per_point(ppp);
            apply_flags(&mut app, Some("home"), Some("player-bar-both"));
            app.show_queue_panel = false;
            app.show_lyrics_panel = false;
            app.show_friends_panel = false;
            app.settings.player_bar_height = 150.0;
            app.settings.waveform_seek = true;
            if name == "arranged-mode" {
                crate::ui::player_bar::set_arranging(&ctx, true);
            }
            if name == "arranged-moved" {
                let mut slots: Vec<BarSlot> =
                    bar_default(crate::settings::TransportSide::Left)
                        .into_iter()
                        .filter(|slot| slot.item != BarItem::Transport)
                        .collect();
                let seek = slots.iter().position(|slot| slot.item == BarItem::Seek);
                slots.insert(seek.map_or(0, |at| at + 1), BarSlot::new(BarItem::Transport));
                for slot in &mut slots {
                    match slot.item {
                        BarItem::Heart => slot.shown = false,
                        BarItem::Mute => slot.free = Some(0.05),
                        _ => {}
                    }
                }
                app.settings.player_bar_layout = Some(slots);
            }
            dump_frames(&ctx, &mut app, &dir, name, ppp, egui::vec2(1920.0, 1040.0) / ppp);
            app.backend.shutdown();
        }
    }

    /// Not a test: what the horizon glow costs a frame. Her window, the demo
    /// playing here, the bar's own visualizer off; frames with the glow on
    /// and off, taken in turns so a busy machine weighs on both alike.
    /// Prints the median frame time of each, with and without painting the
    /// triangles' layout (tessellation).
    #[test]
    #[ignore]
    #[cfg(feature = "demo")]
    fn time_the_horizon_glow() {
        let ppp = 0.8_f32;
        let size = egui::vec2(1920.0, 1040.0) / ppp;
        let mut runs = Vec::new();
        for glow in [true, false] {
            let (ctx, mut app) = accessible_app(if glow { "glow-time-on" } else { "glow-time-off" });
            ctx.set_pixels_per_point(ppp);
            apply_flags(&mut app, Some("home"), Some("player-bar-spectrum"));
            app.show_queue_panel = false;
            app.show_lyrics_panel = false;
            app.show_friends_panel = false;
            app.settings.player_bar_vis = crate::settings::PlayerBarVis::Off;
            app.settings.horizon_glow = glow;
            runs.push((glow, ctx, app, Vec::new(), Vec::new()));
        }
        for frame in 0..400 {
            for (_, ctx, app, run_ms, all_ms) in &mut runs {
                app.winamp.tap.push(&demo_sound(), 1.0);
                let start = std::time::Instant::now();
                let mut output = ctx.run_ui(
                    egui::RawInput {
                        screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
                        time: Some(f64::from(frame) / 60.0),
                        ..Default::default()
                    },
                    |ui| app.frame_ui(ui),
                );
                let ran = start.elapsed();
                let shapes = std::mem::take(&mut output.shapes);
                let _ = ctx.tessellate(shapes, ppp);
                let all = start.elapsed();
                output.textures_delta.clear();
                if frame >= 40 {
                    run_ms.push(ran.as_secs_f64() * 1000.0);
                    all_ms.push(all.as_secs_f64() * 1000.0);
                }
            }
            std::thread::sleep(std::time::Duration::from_millis(4));
        }
        let median = |values: &mut Vec<f64>| {
            values.sort_by(f64::total_cmp);
            values[values.len() / 2]
        };
        for (glow, _, app, run_ms, all_ms) in &mut runs {
            println!(
                "GLOW {}: frame {:.3} ms, with tessellation {:.3} ms (median of {})",
                if *glow { "on " } else { "off" },
                median(run_ms),
                median(all_ms),
                run_ms.len()
            );
            app.backend.shutdown();
        }
    }

    /// Not a test: the horizon glow on and off by turns, a minute each, five
    /// times, in one copy of the app paced at 60 frames a second, so the
    /// machine's load is the same for both. GLOW_BLOCK_SECS and GLOW_TURNS
    /// change the length and count.
    #[test]
    #[ignore]
    #[cfg(feature = "demo")]
    fn time_the_horizon_glow_by_turns() {
        let secs: f64 = std::env::var("GLOW_BLOCK_SECS")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(60.0);
        let turns: usize = std::env::var("GLOW_TURNS")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(5);
        let ppp = 0.8_f32;
        let size = egui::vec2(1920.0, 1040.0) / ppp;
        let (ctx, mut app) = accessible_app("glow-turns");
        ctx.set_pixels_per_point(ppp);
        apply_flags(&mut app, Some("home"), Some("player-bar-spectrum"));
        app.show_queue_panel = false;
        app.show_lyrics_panel = false;
        app.show_friends_panel = false;
        app.settings.player_bar_vis = crate::settings::PlayerBarVis::Off;
        let budget = std::time::Duration::from_secs_f64(1.0 / 60.0);
        let begun = std::time::Instant::now();
        let mut frame = 0u32;
        let mut sums: [Vec<f64>; 2] = [Vec::new(), Vec::new()];
        for turn in 0..turns * 2 {
            let glow = turn % 2 == 0;
            app.settings.horizon_glow = glow;
            let block = std::time::Instant::now();
            let mut ms = Vec::new();
            let mut long = 0usize;
            let mut skipped = 0;
            while block.elapsed().as_secs_f64() < secs {
                app.winamp.tap.push(&demo_sound(), 1.0);
                let start = std::time::Instant::now();
                let mut output = ctx.run_ui(
                    egui::RawInput {
                        screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
                        time: Some(begun.elapsed().as_secs_f64()),
                        ..Default::default()
                    },
                    |ui| app.frame_ui(ui),
                );
                let shapes = std::mem::take(&mut output.shapes);
                let _ = ctx.tessellate(shapes, ppp);
                output.textures_delta.clear();
                let took = start.elapsed();
                frame += 1;
                // The glow fades in and out over 0.3 s: skip the first second.
                if skipped < 60 {
                    skipped += 1;
                } else {
                    ms.push(took.as_secs_f64() * 1000.0);
                    if took > budget {
                        long += 1;
                    }
                }
                if let Some(rest) = budget.checked_sub(took) {
                    std::thread::sleep(rest);
                }
            }
            let mut sorted = ms.clone();
            sorted.sort_by(f64::total_cmp);
            let pick = |q: f64| sorted[((sorted.len() - 1) as f64 * q) as usize];
            let mean = ms.iter().sum::<f64>() / ms.len() as f64;
            println!(
                "TURN {:2} glow {}: {} frames in {:.0} s ({:.1} a second), median {:.3} ms, p95 {:.3} ms, mean {:.3} ms, over 16.7 ms {}",
                turn + 1,
                if glow { "on " } else { "off" },
                ms.len() + skipped,
                block.elapsed().as_secs_f64(),
                (ms.len() + skipped) as f64 / block.elapsed().as_secs_f64(),
                pick(0.5),
                pick(0.95),
                mean,
                long
            );
            sums[usize::from(!glow)].push(pick(0.5));
        }
        let avg = |v: &Vec<f64>| v.iter().sum::<f64>() / v.len() as f64;
        println!(
            "GLOW TURNS: mean of the turn medians, on {:.3} ms, off {:.3} ms, over {} frames",
            avg(&sums[0]),
            avg(&sums[1]),
            frame
        );
        app.backend.shutdown();
    }

    /// Not a test: the horizon glow for a picture, dark, the demo playing in
    /// her window (1920 by 1040 pixels at zoom 0.8), with the glow on and
    /// off.
    #[test]
    #[ignore]
    #[cfg(feature = "demo")]
    fn dump_the_horizon_glow() {
        let Some(dir) = std::env::var_os("SHOT_DUMP") else {
            return;
        };
        let dir = std::path::PathBuf::from(dir);
        let ppp = 0.8_f32;
        for (look, glow) in [("on", true), ("off", false)] {
            let (ctx, mut app) = accessible_app("glow-picture");
            ctx.set_pixels_per_point(ppp);
            // Playing here, in the cover's colours; the bar's own
            // visualizer off, as hers is.
            apply_flags(&mut app, Some("home"), Some("player-bar-spectrum"));
            app.show_queue_panel = false;
            app.show_lyrics_panel = false;
            app.show_friends_panel = false;
            app.settings.player_bar_vis = crate::settings::PlayerBarVis::Off;
            app.settings.horizon_glow = glow;
            let name = format!("glow-{look}");
            dump_frames(
                &ctx,
                &mut app,
                &dir,
                &name,
                ppp,
                egui::vec2(1920.0, 1040.0) / ppp,
            );
            app.backend.shutdown();
        }
    }

    /// Runs `app` for 24 frames in a window `size` points wide at `ppp`,
    /// then writes the last frame's triangles and textures to `dir` as
    /// `name`, for a script to paint.
    #[cfg(feature = "demo")]
    fn dump_frames(
        ctx: &egui::Context,
        app: &mut App,
        dir: &std::path::Path,
        name: &str,
        ppp: f32,
        size: egui::Vec2,
    ) {
        dump_frames_with(ctx, app, dir, name, ppp, size, Vec::new());
    }

    /// [`dump_frames`] with `events` sent every frame, such as a key held.
    #[cfg(feature = "demo")]
    fn dump_frames_with(
        ctx: &egui::Context,
        app: &mut App,
        dir: &std::path::Path,
        name: &str,
        ppp: f32,
        size: egui::Vec2,
        events: Vec<egui::Event>,
    ) {
        use std::io::Write as _;
        let key = |id: egui::TextureId| match id {
            egui::TextureId::Managed(n) => n,
            egui::TextureId::User(n) => n | (1 << 40),
        };
        let mut textures: std::collections::HashMap<u64, egui::ColorImage> =
            std::collections::HashMap::new();
        let mut shapes = Vec::new();
        // On from the context's last frame: egui's history must never see
        // time go back.
        let start = ctx.input(|input| input.time) + 1.0 / 60.0;
        for frame in 0..24 {
            app.winamp.tap.push(&demo_sound(), 1.0);
            let mut output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
                    time: Some(start + f64::from(frame) / 60.0),
                    events: events.clone(),
                    ..Default::default()
                },
                |ui| app.frame_ui(ui),
            );
            for (id, delta) in output
                .textures_delta
                .set
                .iter()
                .flat_map(|(id, deltas)| deltas.iter().map(move |delta| (id, delta)))
            {
                let egui::ImageData::Color(image) = &delta.image;
                match delta.pos {
                    None => {
                        textures.insert(key(*id), (**image).clone());
                    }
                    Some([x, y]) => {
                        if let Some(whole) = textures.get_mut(&key(*id)) {
                            for row in 0..image.size[1] {
                                for column in 0..image.size[0] {
                                    whole.pixels[(y + row) * whole.size[0] + x + column] =
                                        image.pixels[row * image.size[0] + column];
                                }
                            }
                        }
                    }
                }
            }
            for id in &output.textures_delta.free {
                textures.remove(&key(*id));
            }
            output.textures_delta.clear();
            shapes = output.shapes;
            std::thread::sleep(std::time::Duration::from_millis(16));
        }
        let mut file = std::io::BufWriter::new(
            std::fs::File::create(dir.join(format!("{name}.mesh"))).unwrap(),
        );
        for value in [ppp, size.x, size.y] {
            file.write_all(&value.to_le_bytes()).unwrap();
        }
        for primitive in ctx.tessellate(shapes, ppp) {
            let egui::epaint::Primitive::Mesh(mesh) = primitive.primitive else {
                continue;
            };
            let clip = primitive.clip_rect;
            for value in [clip.min.x, clip.min.y, clip.max.x, clip.max.y] {
                file.write_all(&value.to_le_bytes()).unwrap();
            }
            file.write_all(&key(mesh.texture_id).to_le_bytes()).unwrap();
            file.write_all(&(mesh.vertices.len() as u32).to_le_bytes())
                .unwrap();
            file.write_all(&(mesh.indices.len() as u32).to_le_bytes())
                .unwrap();
            for vertex in &mesh.vertices {
                for value in [vertex.pos.x, vertex.pos.y, vertex.uv.x, vertex.uv.y] {
                    file.write_all(&value.to_le_bytes()).unwrap();
                }
                file.write_all(&vertex.color.to_array()).unwrap();
            }
            for index in &mesh.indices {
                file.write_all(&index.to_le_bytes()).unwrap();
            }
        }
        for (id, image) in &textures {
            let mut file = std::io::BufWriter::new(
                std::fs::File::create(dir.join(format!("{name}.tex{id}"))).unwrap(),
            );
            file.write_all(&(image.size[0] as u32).to_le_bytes())
                .unwrap();
            file.write_all(&(image.size[1] as u32).to_le_bytes())
                .unwrap();
            for pixel in &image.pixels {
                file.write_all(&pixel.to_array()).unwrap();
            }
        }
    }

    /// SHOT_DUMP=dir: pictures of the folder colors (rounds 170-174) and the
    /// shuffle menu (168), dark, from the demo's own library: paint mode in
    /// the Library's list, grid and maps, in either pane, at her window
    /// (1920 by 1040 pixels at zoom 0.8) and a small one (1000 by 560);
    /// the Color panel; the Colors page; the Shuffle button's menu.
    #[test]
    #[ignore]
    #[cfg(feature = "demo")]
    fn dump_the_colors_for_pictures() {
        use egui::accesskit::Role;
        let Some(dir) = std::env::var_os("SHOT_DUMP") else {
            return;
        };
        let dir = std::path::PathBuf::from(dir);
        let her = (0.8_f32, egui::vec2(1920.0 / 0.8, 1040.0 / 0.8));
        let small = (1.0_f32, egui::vec2(1000.0, 560.0));
        let fresh = |name: &str| {
            let (ctx, mut app) = accessible_app(name);
            apply_flags(&mut app, None, Some("folders"));
            app.settings.item_colours = [
                ("folder:f1".to_string(), "#E85AB4".to_string()),
                ("folder:f2".to_string(), "#3A86FF".to_string()),
            ]
            .into();
            app.settings.recent_colours =
                vec!["#E85AB4".into(), "#3A86FF".into(), "#22AA66".into(), "#FFB703".into()];
            (ctx, app)
        };
        let settle = |ctx: &egui::Context, app: &mut App, ppp: f32, size: egui::Vec2| {
            ctx.set_pixels_per_point(ppp);
            let mut tree = None;
            for _ in 0..30 {
                let mut output = ctx.run_ui(
                    egui::RawInput {
                        screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
                        time: Some(ctx.input(|input| input.time) + 1.0 / 60.0),
                        ..Default::default()
                    },
                    |ui| app.frame_ui(ui),
                );
                output.textures_delta.clear();
                tree = output.platform_output.accesskit_update;
            }
            tree.expect("screen-reader tree")
        };
        let at = |tree: &egui::accesskit::TreeUpdate, label: &str, role: Role| {
            tree.nodes
                .iter()
                .find(|(_, node)| node.label() == Some(label) && node.role() == role)
                .and_then(|(_, node)| node.bounds())
                .map(|b| egui::pos2(((b.x0 + b.x1) / 2.0) as f32, ((b.y0 + b.y1) / 2.0) as f32))
        };
        let click = |pos: egui::Pos2, button: egui::PointerButton| {
            vec![
                egui::Event::PointerMoved(pos),
                egui::Event::PointerButton { pos, button, pressed: true, modifiers: egui::Modifiers::NONE },
                egui::Event::PointerButton { pos, button, pressed: false, modifiers: egui::Modifiers::NONE },
            ]
        };
        let send = |ctx: &egui::Context, app: &mut App, size: egui::Vec2, events: Vec<egui::Event>| {
            let mut output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
                    events,
                    time: Some(ctx.input(|input| input.time) + 1.0 / 60.0),
                    ..Default::default()
                },
                |ui| app.frame_ui(ui),
            );
            output.textures_delta.clear();
        };

        // Paint mode in the side Library: list, grid, Tree and Circles.
        for (view, grid, map, circles) in [
            ("list", false, false, false),
            ("grid", true, false, false),
            ("tree", false, true, false),
            ("circles", false, true, true),
        ] {
            for (size_name, (ppp, size), width) in [("her", her, 380.0), ("small", small, 230.0)] {
                for on in [false, true] {
                    let (ctx, mut app) = fresh("colors-pictures");
                    app.settings.sidebar_grid = grid;
                    app.settings.sidebar_map = map;
                    app.settings.sidebar_width = width;
                    app.settings.sidebar_map_width = width + 80.0;
                    let layout = if circles {
                        crate::settings::MapLayout::Circles
                    } else {
                        crate::settings::MapLayout::Tree
                    };
                    app.settings.home.map_layout = layout;
                    app.settings.home.sidebar_map_layout = Some(layout);
                    if on {
                        app.apply(Action::SetPaint { middle: false, on: true }, &ctx);
                    }
                    settle(&ctx, &mut app, ppp, size);
                    let name = format!("paint-{view}-{size_name}-{}", if on { "on" } else { "off" });
                    dump_frames(&ctx, &mut app, &dir, &name, ppp, size);
                    app.backend.shutdown();
                }
            }
        }

        // Paint mode with the Library in the middle.
        for (size_name, (ppp, size)) in [("her", her), ("small", small)] {
            let (ctx, mut app) = fresh("colors-pictures");
            app.open(Page::Library);
            app.apply(Action::SetPaint { middle: true, on: true }, &ctx);
            settle(&ctx, &mut app, ppp, size);
            dump_frames(&ctx, &mut app, &dir, &format!("paint-middle-{size_name}"), ppp, size);
            app.backend.shutdown();
        }

        // The Color panel beside a folder's row, from its right-click menu.
        for (size_name, (ppp, size)) in [("her", her), ("small", small)] {
            let (ctx, mut app) = fresh("colors-pictures");
            let tree = settle(&ctx, &mut app, ppp, size);
            let row = tree
                .nodes
                .iter()
                .find(|(_, node)| {
                    node.label().is_some_and(|label| label.starts_with("Focus"))
                        && node.bounds().is_some_and(|b| b.x0 < 400.0)
                })
                .and_then(|(_, node)| node.bounds())
                .map(|b| egui::pos2(((b.x0 + b.x1) / 2.0) as f32, ((b.y0 + b.y1) / 2.0) as f32));
            if let Some(row) = row {
                send(&ctx, &mut app, size, click(row, egui::PointerButton::Secondary));
                let menu = settle(&ctx, &mut app, ppp, size);
                dump_frames(&ctx, &mut app, &dir, &format!("color-menu-{size_name}"), ppp, size);
                if let Some(colour) = at(&menu, "Color…", Role::Button) {
                    send(&ctx, &mut app, size, click(colour, egui::PointerButton::Primary));
                    settle(&ctx, &mut app, ppp, size);
                    dump_frames(&ctx, &mut app, &dir, &format!("color-panel-{size_name}"), ppp, size);
                }
            }
            app.backend.shutdown();
        }

        // The Colors page.
        for (size_name, (ppp, size)) in [("her", her), ("small", small)] {
            let (ctx, mut app) = fresh("colors-pictures");
            app.settings_category = crate::model::SettingsCategory::Colors;
            app.open(Page::Settings);
            settle(&ctx, &mut app, ppp, size);
            dump_frames(&ctx, &mut app, &dir, &format!("colors-page-{size_name}"), ppp, size);
            app.backend.shutdown();
        }

        // The Shuffle button's menu.
        for (size_name, (ppp, size)) in [("her", her), ("small", small)] {
            let (ctx, mut app) = fresh("colors-pictures");
            app.settings.shuffle_menu = true;
            let tree = settle(&ctx, &mut app, ppp, size);
            let shuffle = tree
                .nodes
                .iter()
                .find(|(_, node)| node.label().is_some_and(|label| label.starts_with("Shuffle")) && node.role() == Role::Button)
                .and_then(|(_, node)| node.bounds())
                .map(|b| egui::pos2(((b.x0 + b.x1) / 2.0) as f32, ((b.y0 + b.y1) / 2.0) as f32));
            if let Some(shuffle) = shuffle {
                send(&ctx, &mut app, size, click(shuffle, egui::PointerButton::Secondary));
                settle(&ctx, &mut app, ppp, size);
                dump_frames(&ctx, &mut app, &dir, &format!("shuffle-menu-{size_name}"), ppp, size);
            }
            app.backend.shutdown();
        }
    }

    /// SHOT_DUMP=dir: her window, 1920 by 1080 pixels at her zoom 0.8, with
    /// three and six pages side by side, for pictures of more panes.
    #[test]
    #[ignore]
    #[cfg(feature = "demo")]
    fn dump_the_panes_for_pictures() {
        let Some(dir) = std::env::var_os("SHOT_DUMP") else {
            return;
        };
        let dir = std::path::PathBuf::from(dir);
        let ppp = 0.8_f32;
        let size = egui::vec2(1920.0 / ppp, 1040.0 / ppp);
        for count in [2_usize, 3, 6] {
            let (ctx, mut app) = accessible_app("pane-pictures");
            ctx.set_pixels_per_point(ppp);
            apply_flags(&mut app, Some("home"), None);
            app.settings.sidebar_visible = true;
            app.settings.more_panes = true;
            app.settings.any_number_of_panes = true;
            app.show_queue_panel = false;
            app.show_lyrics_panel = false;
            app.show_friends_panel = false;
            let pages = [
                Page::Playlist("pl0".into()),
                Page::Album("alb0".into()),
                Page::Artist("art0".into()),
                Page::Playlist("pl1".into()),
                Page::Playlist("pl2".into()),
            ];
            app.apply(Action::OpenInLibraryPane(pages[0].clone()), &ctx);
            for page in pages.iter().skip(1).take(count - 2) {
                app.apply(Action::OpenInNewPane(page.clone()), &ctx);
            }
            app.extra_pane_keys = Some(0);
            dump_frames(&ctx, &mut app, &dir, &format!("panes-{count}"), ppp, size);
            if count == 3 {
                // Ctrl held with the pointer over pane 1, after pane 3 was
                // used: the outline marks pane 3, where a Ctrl+click lands.
                let over = app
                    .pane_rects
                    .iter()
                    .find(|(pane, _)| *pane == crate::model::Pane::Middle)
                    .map(|(_, rect)| rect.center())
                    .expect("pane 1 was drawn");
                dump_frames_with(
                    &ctx,
                    &mut app,
                    &dir,
                    "ctrl-outline",
                    ppp,
                    size,
                    vec![
                        egui::Event::ModifiersChanged(egui::Modifiers::COMMAND),
                        egui::Event::PointerMoved(over),
                    ],
                );
                assert_eq!(app.ctrl_outline, Some(crate::model::Pane::Extra(0)));
            }
            // How long a frame takes with them all drawn, once settled.
            for _ in 0..10 {
                let mut output = ctx.run_ui(
                    egui::RawInput {
                        screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
                        ..Default::default()
                    },
                    |ui| app.frame_ui(ui),
                );
                output.textures_delta.clear();
            }
            let start = Instant::now();
            for _ in 0..60 {
                let mut output = ctx.run_ui(
                    egui::RawInput {
                        screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
                        ..Default::default()
                    },
                    |ui| app.frame_ui(ui),
                );
                output.textures_delta.clear();
                let _ = ctx.tessellate(output.shapes, ppp);
            }
            eprintln!(
                "panes-{count}: {:.2} ms a frame",
                start.elapsed().as_secs_f64() * 1000.0 / 60.0
            );
            app.backend.shutdown();
        }
    }

    /// TIME_WAITS=1: how long the everyday waits take in her window, 1920
    /// by 1040 pixels at zoom 0.8: start to a settled Home, opening a
    /// playlist of 10,000 songs and scrolling it, the first search, and
    /// moving between six panes. Each wait runs frames until what it waits
    /// for is drawn, at most 300, and says how many frames that took. Every
    /// frame is tessellated, as the window would before painting.
    #[test]
    #[ignore]
    #[cfg(feature = "demo")]
    fn time_the_everyday_waits() {
        if std::env::var_os("TIME_WAITS").is_none() {
            return;
        }
        const MOST: usize = 300;
        let ppp = 0.8_f32;
        let size = egui::vec2(1920.0 / ppp, 1040.0 / ppp);

        fn shows(shape: &egui::epaint::Shape, want: &dyn Fn(&str) -> bool) -> bool {
            match shape {
                egui::epaint::Shape::Text(text) => want(&text.galley.job.text),
                egui::epaint::Shape::Vec(shapes) => shapes.iter().any(|shape| shows(shape, want)),
                _ => false,
            }
        }
        /// One frame; whether it drew text `want` accepts, and whether it
        /// asks for the next frame at once (an animation still running).
        fn frame(
            ctx: &egui::Context,
            app: &mut App,
            size: egui::Vec2,
            ppp: f32,
            events: Vec<egui::Event>,
            want: &dyn Fn(&str) -> bool,
        ) -> (bool, bool) {
            let mut output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
                    events,
                    ..Default::default()
                },
                |ui| app.frame_ui(ui),
            );
            output.textures_delta.clear();
            let seen = output
                .shapes
                .iter()
                .any(|clipped| shows(&clipped.shape, want));
            let busy = output
                .viewport_output
                .get(&egui::ViewportId::ROOT)
                .is_some_and(|viewport| viewport.repaint_delay.is_zero());
            let _ = ctx.tessellate(output.shapes, ppp);
            (seen, busy)
        }
        fn report(name: &str, start: Instant, frames: usize, reached: bool) {
            let ms = start.elapsed().as_secs_f64() * 1000.0;
            let note = if reached { "" } else { ", not reached" };
            eprintln!("wait {name}: {ms:.1} ms ({frames} frames{note})");
        }
        /// Frames from `start` until one draws what `want` accepts.
        fn until(
            ctx: &egui::Context,
            app: &mut App,
            size: egui::Vec2,
            ppp: f32,
            want: &dyn Fn(&str) -> bool,
            start: Instant,
            name: &str,
        ) {
            for frames in 1..=MOST {
                if frame(ctx, app, size, ppp, Vec::new(), want).0 {
                    report(name, start, frames, true);
                    return;
                }
            }
            report(name, start, MOST, false);
        }
        fn average(
            ctx: &egui::Context,
            app: &mut App,
            size: egui::Vec2,
            ppp: f32,
            name: &str,
            events: &dyn Fn() -> Vec<egui::Event>,
        ) {
            let start = Instant::now();
            for _ in 0..60 {
                frame(ctx, app, size, ppp, events(), &|_: &str| false);
            }
            eprintln!(
                "wait {name}: {:.2} ms a frame (60 frames)",
                start.elapsed().as_secs_f64() * 1000.0 / 60.0
            );
        }
        let nothing = |_: &str| false;

        // 1. Start to usable: the app made, then frames until Home has
        // drawn and stopped animating for three frames running.
        let start = Instant::now();
        let (ctx, mut app) = accessible_app("time-waits");
        ctx.set_pixels_per_point(ppp);
        apply_flags(&mut app, Some("home"), Some("big-library,huge-playlist"));
        let mut quiet = 0;
        let mut frames = 0;
        while frames < MOST && quiet < 3 {
            frames += 1;
            let (_, busy) = frame(&ctx, &mut app, size, ppp, Vec::new(), &nothing);
            if frames == 1 {
                report("start to first frame", start, 1, true);
            }
            quiet = if busy { 0 } else { quiet + 1 };
        }
        report("start to usable (Home settled)", start, frames, quiet >= 3);

        // 2. Opening a playlist of 10,000 songs, until its rows are drawn.
        let start = Instant::now();
        app.apply(Action::Open(Page::Playlist("pl5".into())), &ctx);
        until(
            &ctx,
            &mut app,
            size,
            ppp,
            &|text: &str| text.starts_with("Huge row "),
            start,
            "open the 10,000-song playlist",
        );
        for _ in 0..10 {
            frame(&ctx, &mut app, size, ppp, Vec::new(), &nothing);
        }
        average(
            &ctx,
            &mut app,
            size,
            ppp,
            "idle on the 10,000-song playlist",
            &Vec::<egui::Event>::new,
        );
        let middle = egui::pos2(size.x * 0.55, size.y * 0.6);
        average(
            &ctx,
            &mut app,
            size,
            ppp,
            "scroll the 10,000-song playlist",
            &|| {
                vec![
                    egui::Event::PointerMoved(middle),
                    egui::Event::MouseWheel {
                        unit: egui::MouseWheelUnit::Point,
                        delta: egui::vec2(0.0, -120.0),
                        modifiers: egui::Modifiers::NONE,
                        phase: egui::TouchPhase::Move,
                    },
                ]
            },
        );
        let (first_row, _) = frame(&ctx, &mut app, size, ppp, Vec::new(), &|text: &str| {
            text == "Huge row 0"
        });
        eprintln!("wait scrolled past the first row: {}", !first_row);

        // 3. The first search. The demo asks nobody, so the answer comes at
        // once, as a local search's would: this times the drawing of it.
        let mut answer = app.search.results.get().cloned().unwrap_or_default();
        if let Some(first) = answer
            .tracks
            .as_mut()
            .and_then(|tracks| tracks.items.first_mut())
        {
            first.name = "Timing marker song".into();
        }
        let query = "timing";
        let start = Instant::now();
        app.search.query = query.into();
        app.apply(Action::Search(query.into()), &ctx);
        app.search.catalogue_pending = false;
        app.search.playlists_pending = false;
        app.search.results = Loadable::Loaded(answer);
        app.search.results_serial = app.search.serial;
        until(
            &ctx,
            &mut app,
            size,
            ppp,
            &|text: &str| text.contains("Timing marker song"),
            start,
            "first search",
        );
        app.backend.shutdown();

        // 4. Six panes, as in `dump_the_panes_for_pictures`, the list keys
        // given to each in turn: that frame and the one after.
        let (ctx, mut app) = accessible_app("time-waits-panes");
        ctx.set_pixels_per_point(ppp);
        apply_flags(&mut app, Some("home"), None);
        app.settings.sidebar_visible = true;
        app.settings.more_panes = true;
        app.settings.any_number_of_panes = true;
        app.show_queue_panel = false;
        app.show_lyrics_panel = false;
        app.show_friends_panel = false;
        app.apply(
            Action::OpenInLibraryPane(Page::Playlist("pl0".into())),
            &ctx,
        );
        for page in [
            Page::Album("alb0".into()),
            Page::Artist("art0".into()),
            Page::Playlist("pl1".into()),
            Page::Playlist("pl2".into()),
        ] {
            app.apply(Action::OpenInNewPane(page), &ctx);
        }
        for _ in 0..30 {
            frame(&ctx, &mut app, size, ppp, Vec::new(), &nothing);
        }
        let all = Instant::now();
        let panes: [(&str, bool, Option<usize>); 6] = [
            ("middle", false, None),
            ("library", true, None),
            ("first extra", false, Some(0)),
            ("second extra", false, Some(1)),
            ("third extra", false, Some(2)),
            ("fourth extra", false, Some(3)),
        ];
        for (name, library, extra) in panes {
            let start = Instant::now();
            app.library_pane_keys = library;
            app.extra_pane_keys = extra;
            frame(&ctx, &mut app, size, ppp, Vec::new(), &nothing);
            frame(&ctx, &mut app, size, ppp, Vec::new(), &nothing);
            report(&format!("focus the {name} pane"), start, 2, true);
        }
        report("focus all six panes in turn", all, 12, true);
        app.backend.shutdown();
    }

    #[test]
    #[ignore]
    #[cfg(feature = "demo")]
    fn dump_the_demo_map_with_its_box() {
        use crate::player::RootlistEntry;
        use crate::settings::MapLeaves;
        use std::io::Write as _;
        let Some(dir) = std::env::var_os("MAP_DUMP") else {
            return;
        };
        let (ctx, mut app) = accessible_app("map-dump");
        apply_flags(&mut app, None, Some("playlist-map,big-library"));
        app.settings.home.map_layout = crate::settings::MapLayout::Tree;
        app.settings.home.map_loose_box = true;
        let full = app.rootlist.clone();
        let playlists = app.library.playlists.get().cloned().unwrap_or_default();
        let folded = full
            .iter()
            .rposition(|entry| matches!(entry, RootlistEntry::FolderEnd))
            .expect("a folder");
        for loose in [1, 5, 60] {
            app.rootlist = full[..=folded + loose].to_vec();
            let kept: std::collections::HashSet<String> = app
                .rootlist
                .iter()
                .filter_map(|entry| match entry {
                    RootlistEntry::Playlist(uri) => Some(uri.clone()),
                    _ => None,
                })
                .collect();
            app.library.playlists = Loadable::Loaded(
                playlists
                    .iter()
                    .filter(|playlist| kept.contains(&playlist.uri))
                    .cloned()
                    .collect(),
            );
            for leaves in [MapLeaves::Line, MapLeaves::Grid, MapLeaves::Clump] {
                for near in [false, true] {
                    app.settings.home.map_leaves = leaves;
                    app.settings.home.map_loose_near = near;
                    settled_map(&ctx, &mut app, vec![]);
                    let mut output = ctx.run_ui(
                        egui::RawInput {
                            screen_rect: Some(egui::Rect::from_min_size(
                                egui::Pos2::ZERO,
                                egui::vec2(1280.0, 800.0),
                            )),
                            ..Default::default()
                        },
                        |ui| app.frame_ui(ui),
                    );
                    output.textures_delta.clear();
                    let primitives = ctx.tessellate(output.shapes, 1.0);
                    let path = std::path::Path::new(&dir)
                        .join(format!("map-{loose}-{leaves:?}-{near}.txt"));
                    let mut file = std::io::BufWriter::new(std::fs::File::create(path).unwrap());
                    for primitive in primitives {
                        let egui::epaint::Primitive::Mesh(mesh) = primitive.primitive else {
                            continue;
                        };
                        let text = mesh.texture_id != egui::TextureId::default()
                            || mesh.vertices.iter().any(|v| v.uv != egui::epaint::WHITE_UV);
                        let clip = primitive.clip_rect;
                        for triangle in mesh.indices.chunks(3) {
                            let [a, b, c] = [0, 1, 2].map(|i| mesh.vertices[triangle[i] as usize]);
                            let colour = a.color.to_srgba_unmultiplied();
                            writeln!(
                                file,
                                "{} {} {} {} {} {} {} {} {} {} {} {} {} {} {}",
                                u8::from(text),
                                colour[0],
                                colour[1],
                                colour[2],
                                colour[3],
                                a.pos.x,
                                a.pos.y,
                                b.pos.x,
                                b.pos.y,
                                c.pos.x,
                                c.pos.y,
                                clip.min.x,
                                clip.min.y,
                                clip.max.x,
                                clip.max.y
                            )
                            .unwrap();
                        }
                    }
                }
            }
        }
        app.backend.shutdown();
    }

    /// The text one frame paints.
    #[cfg(feature = "demo")]
    fn painted_texts(ctx: &egui::Context, app: &mut App) -> Vec<String> {
        fn gather(shape: &egui::Shape, texts: &mut Vec<String>) {
            match shape {
                egui::Shape::Text(text) => texts.push(text.galley.text().to_string()),
                egui::Shape::Vec(shapes) => {
                    for shape in shapes {
                        gather(shape, texts);
                    }
                }
                _ => {}
            }
        }
        let mut output = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(1280.0, 800.0),
                )),
                ..Default::default()
            },
            |ui| app.frame_ui(ui),
        );
        output.textures_delta.clear();
        let mut texts = Vec::new();
        for clipped in &output.shapes {
            gather(&clipped.shape, &mut texts);
        }
        texts
    }

    /// The meshes one frame fills in a plain colour, as `painted_fills`
    /// counts them.
    #[cfg(feature = "demo")]
    fn filled_meshes(ctx: &egui::Context, app: &mut App) -> Vec<egui::Mesh> {
        fn gather(shape: &egui::Shape, fills: &mut Vec<egui::Mesh>) {
            match shape {
                egui::Shape::Mesh(mesh)
                    if mesh.texture_id == egui::TextureId::default()
                        && mesh.vertices.len() >= 6
                        && mesh
                            .vertices
                            .iter()
                            .all(|vertex| vertex.uv == egui::epaint::WHITE_UV) =>
                {
                    fills.push(egui::Mesh::clone(mesh));
                }
                egui::Shape::Vec(shapes) => {
                    for shape in shapes {
                        gather(shape, fills);
                    }
                }
                _ => {}
            }
        }
        let mut output = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(1280.0, 800.0),
                )),
                ..Default::default()
            },
            |ui| app.frame_ui(ui),
        );
        output.textures_delta.clear();
        let mut fills = Vec::new();
        for clipped in &output.shapes {
            gather(&clipped.shape, &mut fills);
        }
        fills
    }

    /// The Colors page (round 173): every folder and playlist in the
    /// Library's order, indented as they lie in folders, each with its
    /// color's code or Automatic; a swatch opens the color panel beside it,
    /// and several ticked are colored at once, one step for Undo.
    #[cfg(feature = "demo")]
    #[test]
    fn the_colors_page_lists_folders_and_playlists_and_colors_several_at_once() {
        use egui::accesskit::{Action as AccessibleAction, Role, TreeUpdate};
        let (ctx, mut app) = accessible_app("colors-page");
        apply_flags(&mut app, None, Some("folders"));
        app.settings.item_colours = [("folder:f1".to_string(), "#E85AB4".to_string())].into();
        app.settings.recent_colours = vec!["#3366FF".into(), "#22AA66".into()];
        app.settings_category = crate::model::SettingsCategory::Colors;
        app.open(Page::Settings);
        let has = |tree: &TreeUpdate, label: &str| {
            tree.nodes
                .iter()
                .any(|(_, node)| node.label() == Some(label) || node.value() == Some(label))
        };
        let count = |tree: &TreeUpdate, label: &str| {
            tree.nodes
                .iter()
                .filter(|(_, node)| node.label() == Some(label) || node.value() == Some(label))
                .count()
        };
        let press = |app: &mut App, tree: &TreeUpdate, label: &str, role: Role| {
            let node = accessible_node(tree, label, role);
            accessible_frame(
                &ctx,
                app,
                vec![accessible_action(node, AccessibleAction::Click, None)],
            );
            accessible_frame(&ctx, app, vec![])
        };

        // Folders and playlists, in the Library's order, Weekend's too
        // though it is closed; those in a folder one step in; then the
        // playlists in no folder that the demo's Library adds.
        let rows = crate::ui::colours::rows(&app);
        let listed: Vec<(&str, usize)> = rows
            .iter()
            .map(|row| (row.key.as_str(), row.nesting))
            .collect();
        let rest_in_no_folder = listed[7..]
            .iter()
            .all(|(key, nesting)| key.starts_with("spotify:playlist:") && *nesting == 0);
        assert!(rest_in_no_folder);
        assert_eq!(
            listed[..7],
            [
                ("folder:f1", 0),
                ("spotify:playlist:pl1", 1),
                ("spotify:playlist:pl2", 1),
                ("folder:f2", 0),
                ("spotify:playlist:pl3", 1),
                ("spotify:playlist:pl4", 0),
                ("spotify:playlist:pl5", 0),
            ]
        );
        assert!(
            rows.iter().all(|row| row.colour.is_some()),
            "each drawn in one"
        );
        // Colored as from the top of the Library, whatever folder the
        // Library has open, and all of it, whatever its filter.
        let from_top: Vec<Option<egui::Color32>> = rows.iter().map(|row| row.colour).collect();
        assert!(!app.settings.home.map_absolute_colours);
        app.library_folder = Some("f2".into());
        app.library.filter = "Focus".into();
        let inside = crate::ui::colours::rows(&app);
        let inside: Vec<Option<egui::Color32>> = inside.iter().map(|row| row.colour).collect();
        assert_eq!(inside, from_top);
        app.library_folder = None;
        app.library.filter.clear();
        let late = rows[1].name.clone();
        let fourth = rows[5].name.clone();
        accessible_frame(&ctx, &mut app, vec![]);
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        assert!(has(&tree, "Folders and playlists"), "its section");
        assert!(has(&tree, "Palettes"), "its section");
        assert!(has(&tree, "#E85AB4"), "Focus's own color");
        assert!(count(&tree, "Automatic") >= 6, "the rest have none");
        for row in &rows[..7] {
            accessible_node(&tree, &format!("Select {}", row.name), Role::CheckBox);
            accessible_node(&tree, &format!("Color of {}", row.name), Role::Button);
        }

        // A swatch opens the color panel beside it, for that playlist.
        let tree = press(&mut app, &tree, &format!("Color of {late}"), Role::Button);
        assert_eq!(
            crate::ui::item_colour::open_now(&ctx).map(|open| open.key),
            Some("spotify:playlist:pl1".to_string())
        );
        let tree = press(&mut app, &tree, "Done", Role::Button);
        assert!(crate::ui::item_colour::open_now(&ctx).is_none(), "closed");

        // Two ticked: the bar counts them, and one color goes to both.
        assert!(!has(&tree, "Color selected…"), "nothing ticked yet");
        let tree = press(&mut app, &tree, "Select Focus", Role::CheckBox);
        let tree = press(&mut app, &tree, &format!("Select {fourth}"), Role::CheckBox);
        assert!(has(&tree, "Selected: 2"), "the bar");
        let tree = press(&mut app, &tree, "Color selected…", Role::Button);
        let open = crate::ui::item_colour::open_now(&ctx).expect("the panel");
        assert_eq!(open.keys, ["folder:f1", "spotify:playlist:pl4"]);
        assert!(has(&tree, "Selected: 2"), "its title");
        let tree = press(&mut app, &tree, "Recent color #3366FF", Role::Button);
        let tree = press(&mut app, &tree, "Recent color #22AA66", Role::Button);
        let colours = |app: &App| app.settings.item_colours.clone();
        let both: std::collections::BTreeMap<String, String> = [
            ("folder:f1".to_string(), "#22AA66".to_string()),
            ("spotify:playlist:pl4".to_string(), "#22AA66".to_string()),
        ]
        .into();
        assert_eq!(colours(&app), both);
        press(&mut app, &tree, "Done", Role::Button);
        // One Undo takes both changes back, from the same panel.
        app.apply(Action::Undo, &ctx);
        assert_eq!(
            colours(&app),
            [("folder:f1".to_string(), "#E85AB4".to_string())].into()
        );
        app.apply(Action::Redo, &ctx);
        assert_eq!(colours(&app), both);

        // Automatic, for both at once, and Undo brings their colors back.
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        assert!(has(&tree, "Selected: 2"), "still ticked");
        let automatic = tree
            .nodes
            .iter()
            .find(|(_, node)| node.label() == Some("Automatic") && node.role() == Role::Button)
            .expect("the bar's Automatic")
            .0;
        accessible_frame(
            &ctx,
            &mut app,
            vec![accessible_action(automatic, AccessibleAction::Click, None)],
        );
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        assert!(colours(&app).is_empty());
        app.apply(Action::Undo, &ctx);
        assert_eq!(colours(&app), both);

        // Clear selection hides the bar.
        let tree = press(&mut app, &tree, "Clear selection", Role::Button);
        assert!(!has(&tree, "Color selected…"));

        // The panel for those ticked closes once another is ticked.
        let tree = press(&mut app, &tree, "Select Focus", Role::CheckBox);
        let tree = press(&mut app, &tree, "Color selected…", Role::Button);
        assert!(crate::ui::item_colour::open_now(&ctx).is_some());
        let tree = press(&mut app, &tree, &format!("Select {fourth}"), Role::CheckBox);
        assert!(crate::ui::item_colour::open_now(&ctx).is_none(), "closed");
        assert!(has(&tree, "Selected: 2"));
        // Escape unticks them all.
        accessible_frame(
            &ctx,
            &mut app,
            vec![keyboard(egui::Key::Escape, egui::Modifiers::NONE)],
        );
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        assert!(!has(&tree, "Color selected…"), "unticked");
        // Leaving the page forgets what was ticked, and closes the panel.
        let tree = press(&mut app, &tree, "Select Focus", Role::CheckBox);
        press(&mut app, &tree, "Color selected…", Role::Button);
        assert!(crate::ui::item_colour::open_now(&ctx).is_some());
        app.open(Page::Home);
        accessible_frame(&ctx, &mut app, vec![]);
        accessible_frame(&ctx, &mut app, vec![]);
        assert!(crate::ui::item_colour::open_now(&ctx).is_none(), "closed");
        app.open(Page::Settings);
        accessible_frame(&ctx, &mut app, vec![]);
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        assert!(!has(&tree, "Color selected…"), "forgotten");
        // So does a palette switch, and a name being typed.
        let tree = press(&mut app, &tree, "Select Focus", Role::CheckBox);
        let tree = press(&mut app, &tree, "Save as new palette", Role::Button);
        assert!(has(&tree, "Selected: 1") && has(&tree, "Cancel"));
        let tree = press(&mut app, &tree, "Sunset", Role::Button);
        assert!(!has(&tree, "Color selected…") && !has(&tree, "Cancel"));

        // Settings' search finds the page's sections.
        app.settings_category = crate::model::SettingsCategory::Look;
        ctx.data_mut(|data| {
            data.insert_temp(
                crate::ui::settings::settings_filter_id(),
                "palette".to_string(),
            );
        });
        accessible_frame(&ctx, &mut app, vec![]);
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        assert!(has(&tree, "Palettes"), "found by search");
        app.backend.shutdown();
    }

    /// Palettes (round 173): a switch keeps the colors there were first, in
    /// the palette in use or, with none, as Mine, so nothing is lost; a
    /// built-in one gives its colors in turn to what lies in no folder;
    /// Undo takes a switch back as one step; a palette is saved as new and
    /// named; a file is added, not used, or refused.
    #[cfg(feature = "demo")]
    #[test]
    fn palettes_switch_keeping_every_color_and_undo_as_one_step() {
        use egui::accesskit::{Action as AccessibleAction, Role, TreeUpdate};
        use std::collections::BTreeMap;
        let (ctx, mut app) = accessible_app("colors-palettes");
        apply_flags(&mut app, None, Some("folders"));
        let mine: BTreeMap<String, String> = [
            ("folder:f1".to_string(), "#E85AB4".to_string()),
            ("spotify:playlist:pl2".to_string(), "#3366FF".to_string()),
        ]
        .into();
        app.settings.item_colours = mine.clone();
        app.settings_category = crate::model::SettingsCategory::Colors;
        app.open(Page::Settings);
        let has = |tree: &TreeUpdate, label: &str| {
            tree.nodes
                .iter()
                .any(|(_, node)| node.label() == Some(label) || node.value() == Some(label))
        };
        let press = |app: &mut App, label: &str| {
            accessible_frame(&ctx, app, vec![]);
            let tree = accessible_frame(&ctx, app, vec![]);
            let node = accessible_node(&tree, label, Role::Button);
            accessible_frame(
                &ctx,
                app,
                vec![accessible_action(node, AccessibleAction::Click, None)],
            );
            accessible_frame(&ctx, app, vec![])
        };
        let colours = |app: &App| app.settings.item_colours.clone();
        let names = |app: &App| -> Vec<String> {
            app.settings
                .colour_palettes
                .iter()
                .map(|palette| palette.name.clone())
                .collect()
        };
        // The name of the saved palette in use.
        let in_use = |app: &App| -> Option<String> {
            let id = app.settings.colour_palette_in_use?;
            app.settings.palette(id).map(|palette| palette.name.clone())
        };
        let rows = crate::ui::colours::rows(&app);
        let sunset = crate::ui::colours::built_in_colours(&rows, &crate::ui::colours::SUNSET);
        // In turn, from the first color again after the fifth.
        let top: Vec<&str> = rows
            .iter()
            .filter(|row| row.nesting == 0)
            .map(|row| sunset[&row.key].as_str())
            .collect();
        assert_eq!(
            top[..6],
            [
                "#FF5F6D", "#FFC371", "#F47B20", "#E8435A", "#8E2C80", "#FF5F6D"
            ]
        );
        assert_eq!(rows[0].key, "folder:f1");
        assert!(!sunset.contains_key("spotify:playlist:pl1"), "in a folder");

        // Sunset: the colors there were are kept as Mine, nothing in use.
        let tree = press(&mut app, "Sunset");
        assert_eq!(colours(&app), sunset, "to what lies in no folder, in turn");
        assert_eq!(names(&app), ["Mine"]);
        assert_eq!(app.settings.colour_palettes[0].colours, mine);
        assert_eq!(app.settings.colour_palette_in_use, None);
        assert!(has(&tree, "Mine"), "its card");

        // Back to Mine, exactly, now in use.
        let tree = press(&mut app, "Mine");
        assert_eq!(colours(&app), mine);
        assert_eq!(in_use(&app).as_deref(), Some("Mine"));
        assert!(has(&tree, "Mine (in use)"));

        // A change while Mine is in use is what it holds after a switch.
        app.apply(
            Action::SetItemColour {
                key: "spotify:playlist:pl5".into(),
                colour: "#22AA66".into(),
            },
            &ctx,
        );
        let changed = colours(&app);
        press(&mut app, "Sea glass");
        assert_eq!(app.settings.colour_palettes[0].colours, changed);
        assert_eq!(colours(&app)["folder:f1"], "#2BBBD8");
        assert_eq!(app.settings.colour_palette_in_use, None);
        // Undo takes the switch back in one step, Mine in use again.
        app.apply(Action::Undo, &ctx);
        assert_eq!(colours(&app), changed);
        assert_eq!(in_use(&app).as_deref(), Some("Mine"));
        app.apply(Action::Redo, &ctx);
        assert_eq!(colours(&app)["folder:f1"], "#2BBBD8");
        assert_eq!(app.settings.colour_palette_in_use, None);

        // The rainbow takes every color away; a built-in's colors are not
        // saved again as a palette of their own.
        press(&mut app, "Automatic (the rainbow)");
        assert!(colours(&app).is_empty());
        assert_eq!(names(&app), ["Mine"]);
        assert_eq!(app.settings.colour_palettes[0].colours, changed, "kept");

        // Save as new palette: named, saved, and in use.
        press(&mut app, "Sunset");
        let tree = press(&mut app, "Save as new palette");
        assert!(has(&tree, "Palette 2"), "the name offered");
        let tree = press(&mut app, "Save");
        assert_eq!(names(&app), ["Mine", "Palette 2"]);
        assert_eq!(app.settings.colour_palettes[1].colours, sunset);
        assert!(has(&tree, "Palette 2 (in use)"));

        // Renamed, it stays in use; deleted, nothing is.
        let id = app.settings.colour_palettes[1].id;
        app.apply(
            Action::RenamePalette {
                id,
                to: "  Dusk ".into(),
            },
            &ctx,
        );
        assert_eq!(names(&app), ["Mine", "Dusk"]);
        assert_eq!(in_use(&app).as_deref(), Some("Dusk"));
        app.apply(Action::DeletePalette(id), &ctx);
        assert_eq!(names(&app), ["Mine"]);
        assert_eq!(app.settings.colour_palette_in_use, None);
        assert_eq!(colours(&app), sunset, "the colors stay");

        // A file: added under a name of its own, not used; a bad one
        // refused, with why.
        let file = crate::ui::colours::palette_file("Mine", &mine);
        app.add_palette_file(file.as_bytes());
        assert_eq!(names(&app), ["Mine", "Mine 2"]);
        assert_eq!(app.settings.colour_palettes[1].colours, mine);
        assert_eq!(colours(&app), sunset, "not used yet");
        let bad = r##"{"sirensong_palette":1,"name":"x","colours":{"spotify:album:a":"#E85AB4"}}"##;
        app.add_palette_file(bad.as_bytes());
        assert_eq!(names(&app), ["Mine", "Mine 2"]);
        assert!(
            app.toasts.iter().any(|toast| toast.message
                == "That palette colors something that isn't a folder or a playlist."),
            "{:?}",
            app.toasts
        );
        app.backend.shutdown();
    }

    /// Undo and Redo of a palette switch (round 173's fixes) go back to
    /// whole palettes, each keeping exactly its own colors, even after
    /// Color… changed some by hand; a palette is known by its number, so
    /// a rename, or one deleted, never makes another the one in use.
    #[cfg(feature = "demo")]
    #[test]
    fn undoing_a_palette_switch_keeps_each_palette_whole() {
        use crate::model::PaletteChoice;
        use std::collections::BTreeMap;
        let (ctx, mut app) = accessible_app("palette-undo");
        apply_flags(&mut app, None, Some("folders"));
        let set = |pairs: &[(&str, &str)]| -> BTreeMap<String, String> {
            pairs
                .iter()
                .map(|(key, colour)| (key.to_string(), colour.to_string()))
                .collect()
        };
        let (x, y) = ("folder:f1", "spotify:playlist:pl4");
        let a = set(&[(x, "#FF0000")]);
        let b = set(&[(x, "#0000FF")]);
        let saved = |id: u64, name: &str, colours: &BTreeMap<String, String>| {
            crate::settings::SavedPalette {
                id,
                name: name.into(),
                colours: colours.clone(),
            }
        };
        app.settings.colour_palettes = vec![saved(1, "A", &a), saved(2, "B", &b)];
        app.settings.item_colours = a.clone();
        app.settings.colour_palette_in_use = Some(1);
        let held = |app: &App, id: u64| app.settings.palette(id).unwrap().colours.clone();
        let colour = |app: &mut App, key: &str, colour: &str| {
            app.apply(
                Action::SetItemColour {
                    key: key.into(),
                    colour: colour.into(),
                },
                &ctx,
            );
        };

        // B, then Color… changes one in it and colors one more.
        app.apply(Action::UsePalette(PaletteChoice::Saved(2)), &ctx);
        assert_eq!(app.settings.item_colours, b);
        colour(&mut app, x, "#00FF00");
        colour(&mut app, y, "#FFFF00");
        let b_now = set(&[(x, "#00FF00"), (y, "#FFFF00")]);
        // Undo: A as it was, and B keeps what was done in it.
        app.apply(Action::Undo, &ctx);
        assert_eq!(app.settings.colour_palette_in_use, Some(1));
        assert_eq!(app.settings.item_colours, a);
        assert_eq!(held(&app, 2), b_now);
        // Redo: B with those changes, and A as it was.
        app.apply(Action::Redo, &ctx);
        assert_eq!(app.settings.colour_palette_in_use, Some(2));
        assert_eq!(app.settings.item_colours, b_now);
        assert_eq!(held(&app, 1), a);
        // A change in B after the Redo, then Undo again: still apart.
        colour(&mut app, y, "#FF00FF");
        app.apply(Action::Undo, &ctx);
        assert_eq!(app.settings.item_colours, a);
        assert_eq!(held(&app, 2), set(&[(x, "#00FF00"), (y, "#FF00FF")]));
        app.apply(Action::Redo, &ctx);
        // Switching on keeps them apart too.
        app.apply(Action::UsePalette(PaletteChoice::Saved(1)), &ctx);
        assert_eq!(app.settings.item_colours, a);
        assert_eq!(held(&app, 2), set(&[(x, "#00FF00"), (y, "#FF00FF")]));
        app.apply(Action::UsePalette(PaletteChoice::Saved(2)), &ctx);

        // A renamed, and B given A's old name: Undo goes back to A by its
        // number, and B's colors are untouched.
        let b_held = app.settings.item_colours.clone();
        app.apply(
            Action::RenamePalette {
                id: 1,
                to: "Old".into(),
            },
            &ctx,
        );
        app.apply(
            Action::RenamePalette {
                id: 2,
                to: "A".into(),
            },
            &ctx,
        );
        app.apply(Action::Undo, &ctx);
        assert_eq!(app.settings.colour_palette_in_use, Some(1));
        assert_eq!(app.settings.item_colours, a);
        assert_eq!(held(&app, 2), b_held);
        // A deleted: Undo of the switch to it leaves nothing in use.
        app.apply(Action::Redo, &ctx);
        app.apply(Action::DeletePalette(1), &ctx);
        app.apply(Action::Undo, &ctx);
        assert_eq!(app.settings.colour_palette_in_use, None);
        assert_eq!(app.settings.item_colours, a, "the colors it had");
        assert_eq!(held(&app, 2), b_held);

        // With nothing in use, a press records none in use before it,
        // though a saved palette holds the same colors.
        app.settings.colour_palettes = vec![saved(3, "C", &a)];
        app.settings.item_colours = a.clone();
        app.settings.colour_palette_in_use = None;
        app.apply(Action::UsePalette(PaletteChoice::Automatic), &ctx);
        assert!(app.settings.item_colours.is_empty());
        app.apply(Action::Undo, &ctx);
        assert_eq!(app.settings.colour_palette_in_use, None);
        assert_eq!(app.settings.item_colours, a);
        app.backend.shutdown();
    }

    /// Folders' colours can end with their folders: every node a colour
    /// lay behind still has it behind it, out to its far edge, and none
    /// runs to the edge of the map. What is in no folder has a colour
    /// behind it only with the box on, which ends or runs on as they do.
    #[cfg(feature = "demo")]
    #[test]
    fn folder_colours_can_end_with_their_folders() {
        let (ctx, mut app) = accessible_app("map-fit");
        apply_flags(&mut app, None, Some("playlist-map,big-library"));
        app.settings.home.map_layout = crate::settings::MapLayout::Tree;
        assert!(!app.settings.home.map_folder_fit && !app.settings.home.map_loose_box);
        let inside = |mesh: &egui::Mesh, at: egui::Pos2| {
            mesh.indices.chunks(3).any(|corners| {
                let [a, b, c] = [0, 1, 2].map(|corner| mesh.vertices[corners[corner] as usize].pos);
                let side = |from: egui::Pos2, to: egui::Pos2| {
                    (to.x - from.x) * (at.y - from.y) - (to.y - from.y) * (at.x - from.x)
                };
                let sides = [side(a, b), side(b, c), side(c, a)];
                sides.iter().all(|side| *side >= 0.0) || sides.iter().all(|side| *side <= 0.0)
            })
        };
        // The names of the nodes with a colour behind their far edge, and
        // how far out the colours run.
        let look = |ctx: &egui::Context, app: &mut App, fit: bool, boxed: bool| {
            app.settings.home.map_folder_fit = fit;
            app.settings.home.map_loose_box = boxed;
            let tree = settled_map(ctx, app, vec![]);
            let nodes = map_nodes(&tree);
            let hub = nodes
                .iter()
                .find(|(name, _)| name == "Library" || name.starts_with("Library, "))
                .expect("the root")
                .1
                .center();
            let meshes = filled_meshes(ctx, app);
            let covered: std::collections::BTreeSet<String> = nodes
                .iter()
                .filter(|(_, rect)| {
                    let out = (rect.center() - hub).normalized();
                    let far = rect.center() + out * rect.width() / 2.0;
                    out.is_finite() && meshes.iter().any(|mesh| inside(mesh, far))
                })
                .map(|(name, _)| name.clone())
                .collect();
            let reach = meshes
                .iter()
                .flat_map(|mesh| &mesh.vertices)
                .map(|vertex| vertex.pos.distance(hub))
                .fold(0.0, f32::max);
            (covered, reach, meshes.len())
        };
        let (edge, edge_reach, edge_count) = look(&ctx, &mut app, false, false);
        let (fit, fit_reach, fit_count) = look(&ctx, &mut app, true, false);
        assert!(edge.len() > 100, "{} nodes on a colour", edge.len());
        assert_eq!(fit, edge, "the same nodes on a colour");
        assert_eq!(fit_count, edge_count);
        assert!(fit_reach < edge_reach - 50.0, "{fit_reach} of {edge_reach}");

        let (boxed, boxed_reach, boxed_count) = look(&ctx, &mut app, true, true);
        assert_eq!(boxed_count, fit_count + 1, "one box");
        assert!(
            boxed.len() >= fit.len() + 40,
            "{} from {}",
            boxed.len(),
            fit.len()
        );
        assert!(boxed_reach < edge_reach - 50.0);
        let (run_on, _, _) = look(&ctx, &mut app, false, true);
        assert_eq!(run_on, boxed, "the same nodes on the box");
        app.settings.home.map_loose_branch = false;
        let (_, _, without) = look(&ctx, &mut app, true, true);
        assert_eq!(without, fit_count, "no branch, no box");
        app.backend.shutdown();
    }

    /// With folders in colour, a folder in the tree is its band and its
    /// name: nothing is painted where it sits, deep down or near the root,
    /// as a node was before, and is again with the colours off. In circles
    /// its circle is drawn round what it holds, never as a node of its own.
    #[cfg(feature = "demo")]
    #[test]
    fn folders_in_colour_are_drawn_as_no_node() {
        let (ctx, mut app) = accessible_app("map-no-folder-nodes");
        apply_flags(&mut app, None, Some("playlist-map,big-library"));
        app.settings.home.map_layout = crate::settings::MapLayout::Tree;
        let painted_on_folders = |ctx: &egui::Context, app: &mut App| {
            let tree = settled_map(ctx, app, vec![]);
            let folders: Vec<egui::Rect> = map_nodes(&tree)
                .into_iter()
                .filter(|(name, _)| name.starts_with("Folder ") || name.starts_with("Inside "))
                .map(|(_, rect)| rect)
                .collect();
            assert!(folders.len() >= 10, "{} folders on the map", folders.len());
            let circles = painted_circles(ctx, app);
            folders
                .iter()
                .filter(|folder| {
                    circles
                        .iter()
                        .any(|(centre, _)| centre.distance(folder.center()) < 1.5)
                })
                .count()
        };
        assert_eq!(painted_on_folders(&ctx, &mut app), 0, "no folder drawn as a node");
        app.settings.home.map_folder_bands = false;
        assert!(painted_on_folders(&ctx, &mut app) > 0, "nodes again without the colours");

        app.backend.shutdown();

        let (ctx, mut app) = accessible_app("map-no-folder-nodes-circles");
        apply_flags(&mut app, None, Some("playlist-map,folders"));
        app.settings.home.map_layout = crate::settings::MapLayout::Circles;
        let tree = settled_map(&ctx, &mut app, vec![]);
        let folder = map_node(&tree, "Focus").expect("the folder");
        let inside = map_node(&tree, "Late night focus").expect("what it holds");
        let reach = folder.center().distance(inside.center());
        for (centre, radius) in painted_circles(&ctx, &mut app) {
            if centre.distance(folder.center()) < 1.5 {
                assert!(radius > reach, "a circle round what it holds: {radius} <= {reach}");
            }
        }
        app.backend.shutdown();
    }

    /// Only what I ask for, ticked in Settings, takes away what Spotify
    /// suggests: Home's Made for you, top mixes, new releases and
    /// recommendations, an artist's Fans also like, and Autoplay, whose own
    /// switch then cannot be turned on. What was asked for stays.
    #[test]
    fn only_what_i_ask_for_hides_spotifys_suggestions() {
        use egui::accesskit::{Action as Do, Role};
        let (ctx, mut app) = accessible_app("only-asked");
        // The Settings category with the rows this looks at.
        app.settings_category = crate::model::SettingsCategory::LibraryHome;
        app.settings.autoplay = true;
        // A page as tall as Home with all its shelves, drawn twice so the
        // second frame has every shelf's size.
        let shows = |app: &mut App, view: fn(&mut App, &mut egui::Ui), title: &str| {
            let size = egui::vec2(1280.0, 3200.0);
            view_frame_sized(&ctx, app, vec![], view, size);
            view_frame_sized(&ctx, app, vec![], view, size)
                .iter()
                .any(|(text, _)| text == title)
        };
        fn home(app: &mut App, ui: &mut egui::Ui) {
            crate::ui::home::show(app, ui);
        }
        fn artist(app: &mut App, ui: &mut egui::Ui) {
            crate::ui::artist::show(app, ui, "art0");
        }
        for title in ["Made for you", "New releases", "Recommended for you"] {
            assert!(shows(&mut app, home, title), "{title} shows by default");
        }
        assert!(shows(&mut app, artist, "Fans also like"));
        assert!(app.settings.autoplay_on());

        app.open(Page::Settings);
        accessible_frame(&ctx, &mut app, vec![]);
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        let only = accessible_node(&tree, "Only what I ask for", Role::CheckBox);
        accessible_frame(
            &ctx,
            &mut app,
            vec![accessible_action(only, Do::Click, None)],
        );
        assert!(app.settings.only_what_i_ask_for);
        assert!(!app.settings.autoplay_on(), "no Autoplay");
        // Autoplay is under Listening.
        app.settings_category = crate::model::SettingsCategory::Listening;
        accessible_frame(&ctx, &mut app, vec![]);
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        let autoplay = tree
            .nodes
            .iter()
            .find(|(_, node)| node.label() == Some("Autoplay"))
            .map(|(_, node)| node)
            .expect("the Autoplay switch");
        assert!(autoplay.is_disabled(), "Autoplay's switch is off limits");
        // Nothing suggested is asked of Spotify, however Home is loaded.
        app.home.made_for_you_loading = false;
        app.home.new_releases_loading = false;
        app.apply(Action::Reload(Page::Home), &ctx);
        app.apply(Action::Open(Page::NewReleases), &ctx);
        assert!(!app.home.made_for_you_loading && !app.home.new_releases_loading);
        assert!(
            !app.home.new_release_tracks.is_loading(),
            "nor the releases' songs"
        );

        for title in [
            "Made for you",
            "Your top mixes",
            "New releases",
            "Recommended for you",
        ] {
            assert!(!shows(&mut app, home, title), "{title} is a suggestion");
        }
        assert!(!shows(&mut app, artist, "Fans also like"));
        assert!(
            shows(&mut app, artist, "Popular"),
            "the artist asked for stays"
        );
        for title in ["Recently played", "Your top songs"] {
            assert!(shows(&mut app, home, title), "{title} is the account's own");
        }
        app.backend.shutdown();
    }

    /// Show version, ticked in Settings, puts Spotifast's version and this
    /// fork's in the top bar of the borderless window, beside the update
    /// badge; with the desktop's own title bar, which has the title, it
    /// does not.
    #[test]
    fn show_version_puts_the_versions_in_the_borderless_top_bar() {
        use egui::accesskit::{Action as Do, Role};
        let (ctx, mut app) = accessible_app("show-version");
        // The Settings category with the rows this looks at.
        app.settings_category = crate::model::SettingsCategory::Look;
        app.demo_windows_controls = true;
        app.settings.custom_titlebar = true;
        let versions = crate::app::FORK_VERSION.to_owned();
        let bar = |app: &mut App| {
            view_frame(&ctx, app, vec![], crate::ui::topbar::show)
                .iter()
                .any(|(text, _)| *text == versions)
        };
        assert!(!bar(&mut app), "off by default");
        app.open(Page::Settings);
        accessible_frame(&ctx, &mut app, vec![]);
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        let switch = accessible_node(&tree, "Show version", Role::CheckBox);
        accessible_frame(
            &ctx,
            &mut app,
            vec![accessible_action(switch, Do::Click, None)],
        );
        assert!(app.settings.show_version);
        assert!(bar(&mut app), "the versions are in the bar");
        app.settings.custom_titlebar = false;
        assert!(!bar(&mut app), "the desktop's title bar has them already");
        app.backend.shutdown();
    }

    /// The pane tiles follow the search field on the left of the bar, the
    /// devices tile last, then the sleep timer's moon after a gap; the
    /// other buttons are on the right, with the version just before them,
    /// with the Library in its pane or swapped into the middle. The tiles
    /// sit between the arrows beside Back and Forward and the version, and
    /// no two controls overlap. At the window's narrowest the field keeps
    /// its least width, still clear of the rest. As the window narrows, or
    /// the interface zoom grows, the version goes before any button does.
    #[test]
    fn the_pane_tiles_follow_the_field_and_the_rest_keep_right() {
        let (ctx, mut app) = accessible_app("version-place");
        app.demo_windows_controls = true;
        app.settings.custom_titlebar = true;
        app.settings.show_version = true;
        let versions = crate::app::FORK_VERSION.to_owned();
        const FIELD: &str = "What do you want to play?";
        // Each control in the top bar, by what its label starts with, and
        // where it stands from left to right.
        let place = |app: &mut App, width: f32| -> Vec<(String, f64, f64)> {
            let mut output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(width, 800.0),
                    )),
                    ..Default::default()
                },
                |ui| app.frame_ui(ui),
            );
            output.textures_delta.clear();
            let tree = output
                .platform_output
                .accesskit_update
                .expect("screen-reader tree");
            let names = [
                "Back",
                "Forward",
                "Undo",
                "Redo",
                "Refresh everything",
                FIELD,
                "Queue",
                "Lyrics",
                "Connect to a device",
                "Sleep timer",
                versions.as_str(),
                "Mini player",
                "Settings",
            ];
            let mut found: Vec<(String, f64, f64)> = names
                .iter()
                .filter_map(|name| {
                    // A label's text is its value on the screen-reader
                    // tree; the bar's own is the highest of its name.
                    tree.nodes
                        .iter()
                        .filter(|(_, node)| {
                            node.label()
                                .or(node.value())
                                .is_some_and(|label| label.starts_with(name))
                        })
                        .filter_map(|(_, node)| node.bounds())
                        .filter(|bounds| bounds.y1 < 80.0 && bounds.width() > 0.0)
                        .min_by(|a, b| a.y0.total_cmp(&b.y0))
                        .map(|bounds| (name.to_string(), bounds.x0, bounds.x1))
                })
                .collect();
            found.sort_by(|a, b| a.1.total_cmp(&b.1));
            found
        };
        let at = |found: &[(String, f64, f64)], name: &str| {
            found
                .iter()
                .find(|(found, _, _)| found == name)
                .map(|&(_, x0, x1)| (x0, x1))
        };
        let apart = |found: &[(String, f64, f64)], width: f32, why: &str| {
            for pair in found.windows(2) {
                assert!(
                    pair[0].2 <= pair[1].1 + 0.5,
                    "{why}, {width}: {} and {} overlap: {found:?}",
                    pair[0].0,
                    pair[1].0
                );
            }
            assert!(
                found
                    .iter()
                    .all(|&(_, x0, x1)| x0 >= -0.5 && x1 <= f64::from(width) + 0.5),
                "{why}, {width}: a control is off the bar: {found:?}"
            );
        };
        for swapped in [false, true] {
            if swapped {
                app.apply(Action::SwapLibraryPage, &ctx);
            }
            for _ in 0..2 {
                place(&mut app, 1280.0);
            }
            let found = place(&mut app, 1280.0);
            let why = format!("swapped {swapped}");
            apart(&found, 1280.0, &why);
            let x0 = |name: &str| at(&found, name).map(|(x0, _)| x0);
            let version = x0(&versions).expect("the version is in a wide bar");
            let mini = x0("Mini player").expect("the mini player button");
            let settings = x0("Settings").expect("the Settings button");
            let tiles: Vec<f64> = ["Queue", "Lyrics", "Connect to a device", "Sleep timer"]
                .iter()
                .filter_map(|name| x0(name))
                .collect();
            assert_eq!(tiles.len(), 4, "{why}: {found:?}");
            assert!(
                tiles.windows(2).all(|pair| pair[0] < pair[1]),
                "{why}: queue, lyrics, devices, moon in order: {tiles:?}"
            );
            // The moon stands apart from the tiles that open panes: they
            // are 39 pt apart, the moon 16 pt more.
            assert!(
                tiles[2] - tiles[1] < 45.0 && tiles[3] - tiles[2] >= 50.0,
                "{why}: no gap before the moon: {tiles:?}"
            );
            // Back, Forward and the arrows, the field, the tiles, the
            // version, then the buttons on the right.
            let arrows_end = ["Undo", "Redo", "Refresh everything"]
                .iter()
                .filter_map(|name| at(&found, name).map(|(_, x1)| x1))
                .fold(f64::NAN, f64::max);
            assert!(
                !arrows_end.is_nan(),
                "{why}: the arrows are in a wide bar: {found:?}"
            );
            let field = at(&found, FIELD).expect("the search field");
            assert!(
                arrows_end <= field.0 + 0.5 && field.1 <= tiles[0] + 0.5,
                "{why}: the field is between the arrows and the tiles: {found:?}"
            );
            assert!(
                tiles
                    .iter()
                    .all(|&tile| arrows_end < tile && tile < version),
                "{why}: the tiles at {tiles:?} are between the arrows and the version"
            );
            assert!(
                [mini, settings]
                    .iter()
                    .all(|&button| version < button && button > 640.0),
                "{why}: the version at {version} is before the right buttons: {found:?}"
            );
            // At the window's narrowest the field keeps its least width.
            for _ in 0..2 {
                place(&mut app, 1280.0);
            }
            let narrowest = ctx
                .data(|data| data.get_temp::<f32>(egui::Id::new("main-min-width")))
                .unwrap_or(crate::window::MAIN_MIN_SIZE[0])
                .max(crate::window::MAIN_MIN_SIZE[0]);
            place(&mut app, narrowest);
            let found = place(&mut app, narrowest);
            apart(&found, narrowest, &why);
            let field = at(&found, FIELD).expect("the search field at the narrowest");
            assert!(
                field.1 - field.0 >= 79.5,
                "{why}: the field is {} pt wide at {narrowest}: {found:?}",
                field.1 - field.0
            );
            // Narrower, as at a larger zoom: once the version has gone the
            // mini player button is still there.
            let mut gone = false;
            for width in (360..1280).rev().step_by(40) {
                let width = width as f32;
                place(&mut app, width);
                let found = place(&mut app, width);
                let has = |name: &str| at(&found, name).is_some();
                if has(&versions) {
                    assert!(
                        has("Mini player"),
                        "{width}: a button went before the version"
                    );
                } else if has("Mini player") {
                    gone = true;
                }
            }
            assert!(gone, "{why}: the version never gave way");
        }
        app.backend.shutdown();
    }

    /// The request counter, off by default, shows a plain count in the top
    /// bar until Spotify refuses a request, then a percentage of what was
    /// sent by then, in either style, with or without the custom title bar.
    #[test]
    fn the_request_counter_shows_in_the_top_bar() {
        use crate::settings::RequestCounter;
        let (ctx, mut app) = accessible_app("request-counter");
        let bar = |app: &mut App| -> Vec<String> {
            view_frame(&ctx, app, vec![], crate::ui::topbar::show)
                .into_iter()
                .map(|(text, _)| text)
                .filter(|text| text.ends_with('%') || text.ends_with("requests"))
                .collect()
        };
        app.backend.activity().count_for_test(3, false);
        assert!(bar(&mut app).is_empty(), "off by default");
        app.settings.request_counter = RequestCounter::Percent;
        let (sent, limit) = app.backend.activity().request_meter();
        assert_eq!(limit, None, "nothing refused yet");
        assert_eq!(bar(&mut app), vec![format!("{sent} requests")]);
        app.backend.activity().count_for_test(sent, true);
        let (sent, limit) = app.backend.activity().request_meter();
        assert_eq!(limit, Some(sent), "the refusal sets the 100%");
        assert_eq!(bar(&mut app), vec!["100%".to_string()]);
        app.settings.request_counter = RequestCounter::Bar;
        assert_eq!(bar(&mut app), vec!["100%".to_string()]);
        app.settings.request_counter = RequestCounter::Off;
        assert!(bar(&mut app).is_empty());
        app.backend.shutdown();
    }

    /// A large library, hundreds of playlists in folders with every kind
    /// listed, fits in the first view in both layouts, nothing to drag or
    /// zoom to see it all.
    #[cfg(feature = "demo")]
    #[test]
    fn a_large_library_fits_the_map_at_once() {
        use crate::settings::MapLayout;
        for layout in [MapLayout::Tree, MapLayout::Circles] {
            let (ctx, mut app) = accessible_app(&format!("map-large-{layout:?}"));
            apply_flags(&mut app, None, Some("big-library"));
            app.settings.home.map_layout = layout;
            let tree = settled_map(&ctx, &mut app, vec![]);
            let shown = map_nodes(&tree).len();
            assert!(shown >= 320, "{layout:?}: only {shown} in view");
            app.backend.shutdown();
        }
    }

    /// Under the pointer a node grows, and the others move to keep the
    /// usual gap from it and from each other, in both layouts.
    #[cfg(feature = "demo")]
    #[test]
    fn a_hovered_map_node_grows_and_the_others_keep_clear() {
        use crate::settings::MapLayout;
        for layout in [MapLayout::Tree, MapLayout::Circles] {
            let (ctx, mut app) = accessible_app(&format!("map-hover-{layout:?}"));
            apply_flags(&mut app, None, Some("playlist-map,folders"));
            app.settings.home.map_layout = layout;
            let tree = settled_map(&ctx, &mut app, vec![]);
            let before = map_node(&tree, "Berlin nights").expect("in view");
            let tree = settled_map(
                &ctx,
                &mut app,
                vec![egui::Event::PointerMoved(before.center())],
            );
            let after = map_node(&tree, "Berlin nights").expect("still in view");
            assert!(
                after.width() > before.width() && after.width() >= 50.0,
                "{layout:?}: {before:?} grew to {after:?}"
            );
            // Folders' circles hold what is in them; everything else keeps
            // clear of everything else.
            let leaves: Vec<(String, egui::Rect)> = map_nodes(&tree)
                .into_iter()
                .filter(|(label, _)| label.contains(", "))
                .collect();
            assert!(leaves.len() >= 6, "{layout:?}: {leaves:?}");
            for (index, (a, x)) in leaves.iter().enumerate() {
                for (b, y) in &leaves[index + 1..] {
                    let apart = (x.center() - y.center()).length();
                    assert!(
                        apart + 1.0 >= (x.width() + y.width()) / 2.0,
                        "{layout:?}: {a} and {b} overlap"
                    );
                }
            }
            app.backend.shutdown();
        }
    }

    /// Time listened, above the map, makes each node as large as the
    /// time listened to what it plays, a folder as large as what it holds,
    /// says the time when pointed at, and is kept with the settings.
    #[cfg(feature = "demo")]
    #[test]
    fn the_map_sizes_its_nodes_by_listening_when_asked() {
        use egui::accesskit::{Action as Do, Role};
        let (ctx, mut app) = accessible_app("map-listening");
        apply_flags(&mut app, None, Some("playlist-map,folders"));
        let name_of = |app: &App, id: &str| {
            app.library
                .playlists
                .get()
                .and_then(|list| list.iter().find(|playlist| playlist.id == id))
                .map(|playlist| playlist.name.clone())
                .expect("a playlist")
        };
        let (heard, quiet) = (name_of(&app, "pl4"), name_of(&app, "pl1"));
        app.plays.record(
            crate::api::models::Track {
                uri: "spotify:track:heard".into(),
                ..Default::default()
            },
            jiff::Timestamp::now(),
            Some("spotify:playlist:pl4"),
            std::time::Duration::from_secs(3 * 3600),
            0,
        );
        let width = |tree: &egui::accesskit::TreeUpdate, name: &str| {
            map_node(tree, name).expect("in view").width()
        };
        let tree = settled_map(&ctx, &mut app, vec![]);
        let even = width(&tree, &heard) / width(&tree, &quiet);
        assert!(!app.settings.home.map_listening);

        let toggle = accessible_node(&tree, "Time listened", Role::CheckBox);
        let tree = settled_map(
            &ctx,
            &mut app,
            vec![accessible_action(toggle, Do::Click, None)],
        );
        assert!(app.settings.home.map_listening);
        let sized = width(&tree, &heard) / width(&tree, &quiet);
        assert!(
            sized > even * 3.0,
            "the playlist listened to is far larger: {sized} against {even}"
        );
        assert!(
            map_nodes(&tree)
                .iter()
                .any(|(label, _)| label.starts_with(&heard)
                    && label.ends_with("3 hr 0 min listened")),
            "it says how long"
        );

        let toggle = accessible_node(&tree, "Time listened", Role::CheckBox);
        let tree = settled_map(
            &ctx,
            &mut app,
            vec![accessible_action(toggle, Do::Click, None)],
        );
        assert!(!app.settings.home.map_listening);
        let back = width(&tree, &heard) / width(&tree, &quiet);
        assert!(
            (back - even).abs() < 0.01,
            "off, as before: {back} against {even}"
        );
        app.backend.shutdown();
    }

    /// The map works the Library as the sidebar does: a playlist dragged
    /// onto a folder moves into it, a right click opens its row's menu, and
    /// the map can stand in for the sidebar's rows, opening what is clicked
    /// beside it.
    #[cfg(feature = "demo")]
    #[test]
    fn the_map_moves_playlists_opens_their_menus_and_stands_in_for_the_library() {
        use crate::folders::Row;
        let (ctx, mut app) = accessible_app("map-library");
        app.settings.library_opens_beside = true;
        apply_flags(&mut app, None, Some("playlist-map,folders"));
        // Folders change over a playback session, signed in.
        app.local_ready = true;
        app.auth = AuthStatus::Connected {
            username: "demo".into(),
        };
        let rows = app.rootlist.clone();
        app.adopt_rootlist_offline(rows);
        assert!(app.folders_editable());
        let name = app
            .library
            .playlists
            .get()
            .and_then(|list| list.iter().find(|playlist| playlist.id == "pl4"))
            .expect("pl4")
            .name
            .clone();
        let pl4 = Row::Playlist("spotify:playlist:pl4".into());
        assert_eq!(crate::folders::parent(&app.rootlist, &pl4), None);

        // Dragged from the top of the Library onto the Focus folder.
        let tree = settled_map(&ctx, &mut app, vec![]);
        let from = map_node(&tree, &name).expect("pl4 in view").center();
        let to = map_node(&tree, "Focus")
            .expect("the folder in view")
            .center();
        let button = |pos, pressed| egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        let escape = egui::Event::Key {
            key: egui::Key::Escape,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        };
        let drag = |app: &mut App, from: egui::Pos2, to: egui::Pos2, cancel: bool| {
            frame_events(
                &ctx,
                app,
                vec![egui::Event::PointerMoved(from), button(from, true)],
            );
            for step in 1..=10 {
                let at = from + (to - from) * (step as f32 / 10.0);
                frame_events(&ctx, app, vec![egui::Event::PointerMoved(at)]);
            }
            assert!(app.playlist_map.moving(), "it is being moved");
            if cancel {
                frame_events(&ctx, app, vec![escape.clone()]);
            }
            frame_events(&ctx, app, vec![button(to, false)]);
            for _ in 0..3 {
                frame_events(&ctx, app, vec![]);
            }
        };
        // Escape leaves it where it was.
        drag(&mut app, from, to, true);
        assert_eq!(crate::folders::parent(&app.rootlist, &pl4), None, "Escape");
        drag(&mut app, from, to, false);
        assert_eq!(
            crate::folders::parent(&app.rootlist, &pl4).as_deref(),
            Some("f1"),
            "dropped on Focus, it is in Focus at once"
        );
        // Let go on the folder it is in already, it stays where it is.
        let held = app.rootlist.clone();
        let tree = settled_map(&ctx, &mut app, vec![]);
        let from = map_node(&tree, &name).expect("pl4 in view").center();
        let to = map_node(&tree, "Focus").expect("the folder").center();
        drag(&mut app, from, to, false);
        assert_eq!(app.rootlist, held, "nothing moves within its own folder");

        // A right click opens what its row in the Library offers.
        let tree = settled_map(&ctx, &mut app, vec![]);
        let at = map_node(&tree, &name).expect("still on the map").center();
        let right = |pressed| egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Secondary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        accessible_frame(
            &ctx,
            &mut app,
            vec![egui::Event::PointerMoved(at), right(true)],
        );
        accessible_frame(&ctx, &mut app, vec![right(false)]);
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        assert!(
            tree.nodes
                .iter()
                .any(|(_, node)| node.label() == Some("Move to folder")),
            "the playlist's menu"
        );

        // In the sidebar, wider, the map opens what is clicked beside it.
        accessible_frame(
            &ctx,
            &mut app,
            vec![egui::Event::Key {
                key: egui::Key::Escape,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            }],
        );
        app.settings.home.playlist_map = false;
        app.apply(Action::SetLibraryMap(true), &ctx);
        let tree = settled_map(&ctx, &mut app, vec![]);
        let side = |tree: &egui::accesskit::TreeUpdate| {
            tree.nodes
                .iter()
                .filter_map(|(_, node)| {
                    let bounds = node.bounds()?;
                    let label = node.label()?;
                    (node.role() == egui::accesskit::Role::Button
                        && bounds.x1 < 520.0
                        && bounds.y0 > 200.0
                        && bounds.y1 < 700.0)
                        .then(|| (label.to_string(), bounds))
                })
                .collect::<Vec<_>>()
        };
        let shown = side(&tree);
        assert!(
            shown.iter().any(|(label, _)| label == "Focus"),
            "the map is in the sidebar: {shown:?}"
        );
        assert!(
            tree.nodes.iter().any(|(_, node)| {
                node.label() == Some("Show as tree")
                    && node.toggled() == Some(egui::accesskit::Toggled::True)
            }),
            "the map stands in for the Library's rows"
        );
        let (_, bounds) = shown
            .iter()
            .find(|(label, _)| label == &name || label.starts_with(&format!("{name}, ")))
            .expect("pl4 in the sidebar's map");
        let at = egui::pos2(
            ((bounds.x0 + bounds.x1) / 2.0) as f32,
            ((bounds.y0 + bounds.y1) / 2.0) as f32,
        );
        accessible_frame(
            &ctx,
            &mut app,
            vec![egui::Event::PointerMoved(at), button(at, true)],
        );
        accessible_frame(&ctx, &mut app, vec![button(at, false)]);
        accessible_frame(&ctx, &mut app, vec![]);
        assert_eq!(
            app.page(),
            &Page::Playlist("pl4".into()),
            "opened beside the map"
        );
        assert!(app.settings.sidebar_map, "kept with the settings");
        app.backend.shutdown();
    }

    /// A song dragged onto a playlist on the map is added to it, as on the
    /// sidebar's row, asking first when it is there already.
    #[cfg(feature = "demo")]
    #[test]
    fn a_song_dropped_on_a_map_playlist_is_added_to_it() {
        let (ctx, mut app) = accessible_app("map-drop");
        apply_flags(&mut app, None, Some("playlist-map,folders"));
        let tree = settled_map(&ctx, &mut app, vec![]);
        let target = map_node(&tree, "Late night focus")
            .expect("in view")
            .center();
        let start = egui::pos2(NOW_PLAYING_COVER_X, 744.0);
        frame_events(
            &ctx,
            &mut app,
            vec![
                egui::Event::PointerMoved(start),
                egui::Event::PointerButton {
                    pos: start,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
        frame_events(
            &ctx,
            &mut app,
            vec![egui::Event::PointerMoved(start + egui::vec2(20.0, -10.0))],
        );
        assert!(egui::DragAndDrop::has_payload_of_type::<DragTrack>(&ctx));
        for _ in 0..30 {
            frame_events(&ctx, &mut app, vec![egui::Event::PointerMoved(target)]);
        }
        frame_events(
            &ctx,
            &mut app,
            vec![egui::Event::PointerButton {
                pos: target,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: egui::Modifiers::NONE,
            }],
        );
        // The song is in that playlist already, so, as from the sidebar,
        // adding it again is asked about first.
        assert!(
            matches!(
                &app.dialog,
                Some(Dialog::ConfirmPlaylistDuplicates { playlist_id, items, .. })
                    if playlist_id == "pl1" && items[0].uri() == "spotify:track:trk0"
            ),
            "dropping on the map adds to the playlist"
        );
        app.backend.shutdown();
    }

    /// The rolled-up player keeps the real analyser, its repaint cadence,
    /// and its local-audio-only behaviour inside the skin's tiny display.
    #[cfg(feature = "demo")]
    #[test]
    fn the_collapsed_winamp_visualizer_draws_and_repaints_only_while_moving() {
        use crate::settings::VisMode;
        let (ctx, mut app) = accessible_app("winamp-shade-vis");
        app.backend.set_offline(true);
        apply_flags(&mut app, None, Some("winamp-bars,shade"));
        let mut frame = 0;
        let mut draw = |app: &mut App| {
            frame += 1;
            let mut output = ctx.run_ui(
                egui::RawInput {
                    time: Some(f64::from(frame) / 60.0),
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(550.0, 28.0),
                    )),
                    ..Default::default()
                },
                |ui| crate::ui::winamp::show(app, ui),
            );
            output.textures_delta.clear();
            output
        };
        let display = egui::Rect::from_min_size(egui::pos2(158.0, 10.0), egui::vec2(76.0, 10.0));
        let pixels = |output: &egui::FullOutput| {
            output
                .shapes
                .iter()
                .filter_map(|shape| match &shape.shape {
                    egui::Shape::Rect(rect)
                        if display.contains_rect(rect.rect) && rect.rect != display =>
                    {
                        Some(rect.rect)
                    }
                    _ => None,
                })
                .collect::<Vec<_>>()
        };
        let wants_frames = |output: &egui::FullOutput| {
            output.viewport_output[&egui::ViewportId::ROOT].repaint_delay
                < std::time::Duration::from_millis(100)
        };
        draw(&mut app);
        let bars = draw(&mut app);
        assert!(!pixels(&bars).is_empty(), "local sound draws compact bars");
        assert!(
            wants_frames(&bars),
            "shade mode must keep the animation cadence"
        );
        assert!(!app.winamp.analyser.settled());

        // A loading/live item can have no seek duration. That early return
        // must still report that the visualiser is moving.
        app.local.track.as_mut().unwrap().duration_ms = 0;
        assert!(wants_frames(&draw(&mut app)));

        app.settings.vis = VisMode::Scope;
        let wave = draw(&mut app);
        assert_ne!(pixels(&wave), pixels(&bars));
        assert!(wants_frames(&wave));
        assert!(
            pixels(&wave)
                .iter()
                .any(|rect| rect.top() != pixels(&wave)[0].top())
        );

        app.local.playback = crate::player::Playback::Paused;
        draw(&mut app);
        let paused = draw(&mut app);
        let flat = pixels(&paused);
        assert!(!flat.is_empty());
        assert!(flat.iter().all(|rect| rect.top() == flat[0].top()));
        assert!(
            !wants_frames(&paused),
            "a paused scope needs no animation frames"
        );

        app.settings.vis = VisMode::Off;
        draw(&mut app);
        let off = draw(&mut app);
        assert!(pixels(&off).is_empty());
        assert!(!wants_frames(&off));

        // A remote device must not display the old samples left in the tap.
        app.local = Default::default();
        assert!(app.now_playing().is_some_and(|now| !now.local));
        app.settings.vis = VisMode::Bars;
        app.winamp.analyser.reset();
        draw(&mut app);
        let remote = draw(&mut app);
        assert!(pixels(&remote).is_empty());
        assert!(!wants_frames(&remote));
        app.backend.shutdown();
    }

    #[cfg(feature = "demo")]
    #[test]
    fn clicking_the_collapsed_visualizer_cycles_without_unshading_or_seeking() {
        use crate::settings::VisMode;
        let (ctx, mut app) = accessible_app("winamp-shade-vis-click");
        app.backend.set_offline(true);
        apply_flags(&mut app, None, Some("winamp-bars,shade"));
        let draw = |app: &mut App, events: Vec<egui::Event>| {
            let mut output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        crate::ui::winamp::initial_size(&app.settings, &app.winamp.skin),
                    )),
                    events,
                    ..Default::default()
                },
                |ui| crate::ui::winamp::show(app, ui),
            );
            output.textures_delta.clear();
        };
        // The hit target scales with the skin, and remains active when off.
        for scale in 1..=4 {
            app.settings.skin_scale = Some(scale);
            for mode in [VisMode::Bars, VisMode::Scope, VisMode::Off] {
                app.settings.vis = mode;
                draw(&mut app, Vec::new());
                draw(&mut app, Vec::new());
                app.actions.clear();
                let at = egui::pos2(98.0, 7.0) * f32::from(scale);
                draw(&mut app, pointer_click(at, egui::PointerButton::Primary));
                assert!(matches!(app.actions.as_slice(), [Action::CycleVisualiser]));
                assert!(app.settings.winamp_shaded);
                assert!(!app.winamp.time_remaining);
            }
        }
        app.backend.shutdown();
    }

    /// A click just past the end of the mini player's volume bar is near
    /// the balance slider, which egui would hand it to, but it leaves the
    /// balance alone; a click on the balance slider's own track still moves
    /// it (#804).
    #[cfg(feature = "demo")]
    #[test]
    fn a_click_beside_the_balance_slider_leaves_the_balance_centred() {
        let (ctx, mut app) = accessible_app("winamp-balance-halo");
        app.backend.set_offline(true);
        apply_flags(&mut app, None, Some("winamp"));
        let draw = |app: &mut App, events: Vec<egui::Event>| {
            let mut output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(550.0, 232.0),
                    )),
                    events,
                    ..Default::default()
                },
                |ui| app.frame_ui(ui),
            );
            output.textures_delta.clear();
        };
        draw(&mut app, Vec::new());
        draw(&mut app, Vec::new());
        // Two points per skin pixel. The volume bar ends at x 175 and the
        // balance slider starts at 177, both centred on y 63.5.
        let y = 63.5 * 2.0;
        for x in [175.6, 176.4, 176.9] {
            draw(
                &mut app,
                pointer_click(egui::pos2(x * 2.0, y), egui::PointerButton::Primary),
            );
            draw(&mut app, Vec::new());
            assert_eq!(app.settings.balance, 0.0, "a click at x {x}");
        }
        // Just outside the slider, above and below.
        for dy in [-8.0, 8.0] {
            draw(
                &mut app,
                pointer_click(
                    egui::pos2(200.0 * 2.0, y + dy * 2.0),
                    egui::PointerButton::Primary,
                ),
            );
            draw(&mut app, Vec::new());
            assert_eq!(app.settings.balance, 0.0, "a click {dy} skin pixels off");
        }
        // The right end of the balance track.
        draw(
            &mut app,
            pointer_click(egui::pos2(214.0 * 2.0, y), egui::PointerButton::Primary),
        );
        draw(&mut app, Vec::new());
        assert_eq!(app.settings.balance, 1.0);
        app.backend.shutdown();
    }

    /// Every line of the sign-in card is drawn whole, without a scroll bar,
    /// in each state at the smallest main window and a usual one (#782).
    #[test]
    fn the_sign_in_card_fits_what_it_shows_without_scrolling() {
        let (ctx, mut app) = accessible_app("sign-in-card");
        app.backend.set_offline(true);
        let states = [
            AuthStatus::SignedOut,
            AuthStatus::WaitingForBrowser {
                url: "https://accounts.spotify.com/authorize".into(),
            },
            AuthStatus::Connecting,
            // The longest explanations, beside the setup steps.
            AuthStatus::Refused(crate::backend::SignInProblem::SharedRetired),
            AuthStatus::Refused(crate::backend::SignInProblem::AccountNotAllowed),
            AuthStatus::Refused(crate::backend::SignInProblem::MalformedClientId),
        ];
        for size in [
            egui::vec2(
                crate::window::MAIN_MIN_SIZE[0],
                crate::window::MAIN_MIN_SIZE[1],
            ),
            egui::vec2(1280.0, 800.0),
        ] {
            let draw = |app: &mut App, events: Vec<egui::Event>| {
                let mut events = Some(events);
                let mut output = None;
                for _ in 0..6 {
                    let mut frame = ctx.run_ui(
                        egui::RawInput {
                            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
                            events: events.take().unwrap_or_default(),
                            ..Default::default()
                        },
                        |ui| app.frame_ui(ui),
                    );
                    frame.textures_delta.clear();
                    output = Some(frame);
                }
                output.unwrap()
            };
            // The card's title, and that no text in the card is cut off.
            let title = |output: &egui::FullOutput, state: &AuthStatus| {
                let mut title = None;
                for clipped in &output.shapes {
                    if let egui::epaint::Shape::Text(text) = &clipped.shape {
                        let rect = text.galley.rect.translate(text.pos.to_vec2());
                        assert!(
                            clipped.clip_rect.expand(0.5).contains_rect(rect),
                            "{:?} is cut off at {size:?} in {state:?}",
                            text.galley.job.text
                        );
                        if text.galley.job.text == "Sirensong" {
                            title = Some(rect);
                        }
                    }
                }
                title.unwrap_or_else(|| panic!("the card was drawn in {state:?}"))
            };
            for state in &states {
                app.auth = state.clone();
                app.user = None;
                let before = title(&draw(&mut app, Vec::new()), state);
                // A card with nothing hidden has nothing to scroll, and so
                // shows no scroll bar.
                let wheel = vec![
                    egui::Event::PointerMoved(before.center()),
                    egui::Event::MouseWheel {
                        unit: egui::MouseWheelUnit::Point,
                        delta: egui::vec2(0.0, -400.0),
                        modifiers: egui::Modifiers::NONE,
                        phase: egui::TouchPhase::Move,
                    },
                ];
                draw(&mut app, wheel);
                let after = title(&draw(&mut app, Vec::new()), state);
                assert_eq!(before, after, "the card scrolled at {size:?} in {state:?}");
                // Back to the top for the next state.
                let wheel = vec![egui::Event::MouseWheel {
                    unit: egui::MouseWheelUnit::Point,
                    delta: egui::vec2(0.0, 400.0),
                    modifiers: egui::Modifiers::NONE,
                    phase: egui::TouchPhase::Move,
                }];
                draw(&mut app, wheel);
                draw(&mut app, Vec::new());
            }
        }
        app.backend.shutdown();
    }

    /// Home's search log button, off by default, opens the searches kept;
    /// Clear search log forgets them at once.
    #[test]
    fn homes_search_log_button_opens_the_log_and_clear_empties_it() {
        let (ctx, mut app) = accessible_app("search-log-button");
        app.backend.shutdown();
        let size = egui::vec2(1280.0, 800.0);
        let frame = |ctx: &egui::Context, app: &mut App, events: Vec<egui::Event>| {
            view_frame_sized(ctx, app, events, App::frame_ui, size)
        };
        app.open(Page::Home);
        let painted = frame(&ctx, &mut app, vec![]);
        assert!(
            !painted.iter().any(|(text, _)| text == "Search log"),
            "off by default"
        );
        app.settings.search_log_button = true;
        let path = app.dirs.search_log_file();
        app.search_log.record(
            &path,
            crate::search_log::Entry {
                at: "2026-11-12T20:00:00Z".into(),
                query: "bonobo".into(),
                results: Vec::new(),
            },
            None,
        );
        frame(&ctx, &mut app, vec![]);
        let painted = frame(&ctx, &mut app, vec![]);
        let button = sidebar_text(&painted, "Search log").center();
        frame(
            &ctx,
            &mut app,
            pointer_click(button, egui::PointerButton::Primary),
        );
        frame(&ctx, &mut app, vec![]);
        assert!(matches!(
            app.dialog,
            Some(Dialog::SearchLog { open: None, .. })
        ));
        app.apply(Action::ClearSearchLog, &ctx);
        assert!(app.search_log.entries(&path).is_empty());
    }

    /// A playlist left and come back to opens where it was scrolled to,
    /// each playlist its own place, as in Spotify.
    #[test]
    fn a_playlist_comes_back_where_it_was_scrolled_to() {
        let (ctx, mut app) = accessible_app("playlist-scroll-return");
        app.backend.shutdown();
        let size = egui::vec2(1280.0, 700.0);
        let frame = |ctx: &egui::Context, app: &mut App, events: Vec<egui::Event>| {
            view_frame_sized(ctx, app, events, App::frame_ui, size);
        };
        let offset = |app: &App| app.page_scroll.as_ref().map_or(0.0, |(_, at)| *at);
        // Long, and read only as far as its first page, as a big playlist
        // is: the rows further down arrive in windows as they come into view.
        let page = app.playlist_pages.get_mut("pl1").unwrap();
        page.items.total = Some(1300);
        page.items.next_offset = Some(page.items.items.len() as u32);
        app.open(Page::Playlist("pl1".into()));
        for _ in 0..3 {
            frame(&ctx, &mut app, vec![]);
        }
        let wheel = vec![
            egui::Event::PointerMoved(egui::pos2(800.0, 450.0)),
            egui::Event::MouseWheel {
                unit: egui::MouseWheelUnit::Point,
                delta: egui::vec2(0.0, -30000.0),
                modifiers: egui::Modifiers::NONE,
                phase: egui::TouchPhase::Move,
            },
        ];
        frame(&ctx, &mut app, wheel);
        for _ in 0..30 {
            frame(&ctx, &mut app, vec![]);
        }
        let scrolled = offset(&app);
        assert!(scrolled > 5000.0, "scrolled down to {scrolled}");
        app.open(Page::Home);
        for _ in 0..3 {
            frame(&ctx, &mut app, vec![]);
        }
        // Come back while its rows are read again: for a few frames the
        // page is short, and the place waits for it to grow back.
        let rows = std::mem::take(&mut app.playlist_pages.get_mut("pl1").unwrap().items);
        app.open(Page::Playlist("pl1".into()));
        for _ in 0..3 {
            frame(&ctx, &mut app, vec![]);
        }
        assert!(offset(&app) < scrolled, "short while it reloads");
        app.playlist_pages.get_mut("pl1").unwrap().items = rows;
        for _ in 0..5 {
            frame(&ctx, &mut app, vec![]);
        }
        let back = offset(&app);
        assert!(
            (back - scrolled).abs() < 2.0,
            "back at {back}, was {scrolled}"
        );
        // Another playlist keeps its own place: this one opens at its top.
        app.open(Page::Playlist("pl2".into()));
        for _ in 0..3 {
            frame(&ctx, &mut app, vec![]);
        }
        assert!(offset(&app) < 1.0, "another playlist opens at its top");
    }

    /// A toast is wide enough to avoid wrapping every word.
    #[test]
    fn a_toast_is_wide_enough_to_read() {
        let root =
            std::env::temp_dir().join(format!("spotifast-toast-test-{}", std::process::id()));
        let dirs = AppDirs {
            config: root.join("config"),
            state: root.join("state"),
            cache: root.join("cache"),
        };
        let ctx = egui::Context::default();
        let waker = crate::backend::Waker::default();
        waker.attach(&ctx);
        let mut app = App::new(
            &waker,
            dirs,
            Settings::default(),
            AppOptions {
                media_controls: false,
                restore_sign_in: false,
                tray: false,
                autostart: false,
            },
        );
        app.attach(&ctx);
        populate(&mut app);
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(1280.0, 800.0),
            )),
            ..Default::default()
        };
        // A short toast first: the toasts area remembers its size, and a
        // long toast used to inherit the narrow width and wrap inside it.
        app.toast("Saved");
        for _ in 0..2 {
            frame(&ctx, &mut app);
        }
        app.toasts.clear();
        app.toast("Wish You Were Here added to queue");
        // Two frames: an area sizes itself on its first one.
        let mut first = ctx.run_ui(input.clone(), |ui| app.frame_ui(ui));
        first.textures_delta.clear();
        let mut output = ctx.run_ui(input, |ui| app.frame_ui(ui));
        output.textures_delta.clear();

        fn widest_toast_text(shape: &egui::epaint::Shape) -> Option<f32> {
            match shape {
                egui::epaint::Shape::Text(text)
                    if text.galley.job.text.contains("Wish You Were Here") =>
                {
                    Some(text.galley.rect.width())
                }
                egui::epaint::Shape::Vec(shapes) => {
                    shapes.iter().filter_map(widest_toast_text).next()
                }
                _ => None,
            }
        }
        let width = output
            .shapes
            .iter()
            .filter_map(|clipped| widest_toast_text(&clipped.shape))
            .next()
            .expect("the toast's text is painted");
        assert!(
            width > 150.0,
            "one word per line again: the toast text is only {width}px wide"
        );
        app.backend.shutdown();
    }

    /// The shortcuts are longer than a small window is tall, so the
    /// dialog scrolls them rather than running off the bottom with the
    /// Done button somewhere past the edge of the screen.
    #[test]
    fn the_shortcuts_dialog_fits_a_small_window() {
        let root =
            std::env::temp_dir().join(format!("spotifast-shortcuts-test-{}", std::process::id()));
        let dirs = AppDirs {
            config: root.join("config"),
            state: root.join("state"),
            cache: root.join("cache"),
        };
        let ctx = egui::Context::default();
        let waker = crate::backend::Waker::default();
        waker.attach(&ctx);
        let mut app = App::new(
            &waker,
            dirs,
            Settings::default(),
            AppOptions {
                media_controls: false,
                restore_sign_in: false,
                tray: false,
                autostart: false,
            },
        );
        app.attach(&ctx);
        populate(&mut app);
        app.dialog = Some(Dialog::Shortcuts);

        let height = 420.0;
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(900.0, height),
            )),
            ..Default::default()
        };
        // Two frames: the dialog sizes itself on the first.
        let mut first = ctx.run_ui(input.clone(), |ui| app.frame_ui(ui));
        first.textures_delta.clear();
        let mut output = ctx.run_ui(input, |ui| app.frame_ui(ui));
        output.textures_delta.clear();

        let dialog = app.dialog_rect.expect("the dialog drew itself");
        let bottom = dialog.max.y;
        assert!(
            bottom <= height + 1.0,
            "the dialog runs {} pixels past the bottom of a {height}-tall window",
            bottom - height
        );
        app.backend.shutdown();
    }

    /// Playlist forms stay sized to their content even on a tall window.
    #[test]
    fn playlist_dialogs_stay_compact_on_tall_windows() {
        for light in [false, true] {
            for size in [egui::vec2(1280.0, 800.0), egui::vec2(720.0, 1600.0)] {
                for edit in [false, true] {
                    for busy in [false, true] {
                        let (ctx, mut app) = accessible_app("compact-playlist-dialog");
                        app.settings.theme = if light {
                            crate::settings::ThemeChoice::Light
                        } else {
                            crate::settings::ThemeChoice::Dark
                        };
                        app.actions.push(Action::SettingsChanged);
                        app.playlist_busy = busy;
                        let input = egui::RawInput {
                            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
                            ..Default::default()
                        };
                        // The same modal area has already shown a longer dialog.
                        app.dialog = Some(Dialog::Shortcuts);
                        for _ in 0..3 {
                            let mut output = ctx.run_ui(input.clone(), |ui| app.frame_ui(ui));
                            output.textures_delta.clear();
                        }
                        app.dialog = None;
                        let mut output = ctx.run_ui(input.clone(), |ui| app.frame_ui(ui));
                        output.textures_delta.clear();
                        app.dialog = Some(if edit {
                            Dialog::EditPlaylist {
                                id: "pl1".into(),
                                name: "Long Way Home".into(),
                                description: "Songs for the road".into(),
                                public: Some(false),
                                cover: Default::default(),
                            }
                        } else {
                            Dialog::CreatePlaylist {
                                name: "Peak Masculinity".into(),
                                public: false,
                                add_uris: vec!["spotify:track:trk1".into()],
                                into: None,
                            }
                        });
                        for _ in 0..3 {
                            let mut output = ctx.run_ui(input.clone(), |ui| app.frame_ui(ui));
                            output.textures_delta.clear();
                        }
                        let dialog = app.dialog_rect.expect("playlist dialog");
                        let limit = if edit { 600.0 } else { 360.0 };
                        assert!(
                            dialog.height() <= limit,
                            "edit={edit}, busy={busy}, light={light}, size={size:?}: {dialog:?}"
                        );
                        assert!(dialog.top() >= 0.0 && dialog.bottom() <= size.y);
                        app.backend.shutdown();
                    }
                }
            }
        }
    }

    /// Rule: the interface zoom control puts minus on the left and plus
    /// on the right. The setting row's control is right-to-left, which
    /// used to reverse the two buttons.
    #[test]
    fn interface_zoom_puts_minus_on_the_left() {
        let root =
            std::env::temp_dir().join(format!("spotifast-zoom-order-test-{}", std::process::id()));
        let dirs = AppDirs {
            config: root.join("config"),
            state: root.join("state"),
            cache: root.join("cache"),
        };
        let ctx = egui::Context::default();
        let waker = crate::backend::Waker::default();
        waker.attach(&ctx);
        let mut app = App::new(
            &waker,
            dirs,
            Settings::default(),
            AppOptions {
                media_controls: false,
                restore_sign_in: false,
                tray: false,
                autostart: false,
            },
        );
        app.attach(&ctx);
        // The Settings category with the rows this looks at.
        app.settings_category = crate::model::SettingsCategory::Look;
        populate(&mut app);
        app.settings.zoom = 1.0;
        app.open(Page::Settings);

        let mut placed: Vec<(String, f32, f32)> = Vec::new();
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(1280.0, 4000.0),
            )),
            ..Default::default()
        };
        for _ in 0..2 {
            placed.clear();
            let mut output = ctx.run_ui(input.clone(), |ui| app.frame_ui(ui));
            output.textures_delta.clear();
            fn walk(shape: &egui::epaint::Shape, placed: &mut Vec<(String, f32, f32)>) {
                match shape {
                    egui::epaint::Shape::Text(text) => {
                        placed.push((text.galley.job.text.clone(), text.pos.x, text.pos.y))
                    }
                    egui::epaint::Shape::Vec(shapes) => {
                        shapes.iter().for_each(|shape| walk(shape, placed))
                    }
                    _ => {}
                }
            }
            for clipped in &output.shapes {
                walk(&clipped.shape, &mut placed);
            }
        }
        let percent = placed
            .iter()
            .find(|(text, _, _)| text == "100%")
            .unwrap_or_else(|| panic!("the zoom percent was never drawn: {placed:?}"));
        let on_row = |label: &str| -> f32 {
            placed
                .iter()
                .filter(|(text, _, y)| text == label && (y - percent.2).abs() < 8.0)
                .min_by(|a, b| (a.1 - percent.1).abs().total_cmp(&(b.1 - percent.1).abs()))
                .unwrap_or_else(|| panic!("{label} was never drawn next to 100%: {placed:?}"))
                .1
        };
        let minus = on_row("-");
        let plus = on_row("+");
        assert!(
            minus < percent.1 && percent.1 < plus,
            "zoom control should read minus, percent, plus; got - at {minus}, 100% at {}, + at {plus}",
            percent.1
        );
        app.backend.shutdown();
        let _ = std::fs::remove_dir_all(root);
    }

    /// The frame rate is a dial with detents: it stops at the rates
    /// worth having, names the one it is on, and moving it one notch
    /// lands on the next of them rather than somewhere in between.
    #[cfg(feature = "milkdrop")]
    #[test]
    fn the_frame_rate_dial_steps_between_its_stops() {
        let root =
            std::env::temp_dir().join(format!("spotifast-fps-dial-test-{}", std::process::id()));
        let dirs = AppDirs {
            config: root.join("config"),
            state: root.join("state"),
            cache: root.join("cache"),
        };
        let ctx = egui::Context::default();
        let waker = crate::backend::Waker::default();
        waker.attach(&ctx);
        let mut app = App::new(
            &waker,
            dirs,
            Settings::default(),
            AppOptions {
                media_controls: false,
                restore_sign_in: false,
                tray: false,
                autostart: false,
            },
        );
        app.attach(&ctx);
        populate(&mut app);
        app.settings.milkdrop_screen_hz = 144;
        app.settings.milkdrop_fps = 60;
        // The main window's screen is not MilkDrop's: its dial keeps
        // the rate MilkDrop reported.
        app.screen_hz = 60;
        app.open(Page::Settings);

        // Read labels from the real Settings page.
        let drawn = |app: &mut App, ctx: &egui::Context| -> Vec<String> {
            let input = egui::RawInput {
                // Draw the full Settings page, including MilkDrop.
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(1280.0, 4000.0),
                )),
                ..Default::default()
            };
            let mut output = ctx.run_ui(input, |ui| app.frame_ui(ui));
            output.textures_delta.clear();
            let mut said = Vec::new();
            fn walk(shape: &egui::epaint::Shape, said: &mut Vec<String>) {
                match shape {
                    egui::epaint::Shape::Text(text) => said.push(text.galley.job.text.clone()),
                    egui::epaint::Shape::Vec(shapes) => {
                        shapes.iter().for_each(|shape| walk(shape, said))
                    }
                    _ => {}
                }
            }
            for clipped in &output.shapes {
                walk(&clipped.shape, &mut said);
            }
            said
        };

        for _ in 0..3 {
            let said = drawn(&mut app, &ctx);
            assert!(
                said.iter().any(|text| text.contains("60 fps")),
                "the dial names the rate it is on: {said:?}"
            );
        }

        // Every stop can be reached, and each names itself.
        for (rate, expected) in [
            (144, "144 fps, your screen"),
            (0, "Uncapped"),
            (30, "30 fps"),
        ] {
            app.settings.milkdrop_fps = rate;
            let said = drawn(&mut app, &ctx);
            assert!(
                said.iter().any(|text| text == expected),
                "the dial on {rate} should read {expected}: {said:?}"
            );
        }
        app.backend.shutdown();
    }

    /// The visualizers' frame-rate dial names the rate of the screen showing
    /// the main window as the screen's with MilkDrop never opened, and
    /// MilkDrop's until the window's screen has said.
    #[test]
    fn the_visualizer_dial_knows_the_screen_without_milkdrop() {
        let root =
            std::env::temp_dir().join(format!("spotifast-screen-dial-test-{}", std::process::id()));
        let dirs = AppDirs {
            config: root.join("config"),
            state: root.join("state"),
            cache: root.join("cache"),
        };
        let ctx = egui::Context::default();
        let waker = crate::backend::Waker::default();
        waker.attach(&ctx);
        let mut app = App::new(
            &waker,
            dirs,
            Settings::default(),
            AppOptions {
                media_controls: false,
                restore_sign_in: false,
                tray: false,
                autostart: false,
            },
        );
        app.attach(&ctx);
        // The Settings category with the rows this looks at.
        app.settings_category = crate::model::SettingsCategory::Look;
        populate(&mut app);
        app.open(Page::Settings);

        // Read labels from the real Settings page.
        let drawn = |app: &mut App, ctx: &egui::Context| -> Vec<String> {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(1280.0, 4000.0),
                )),
                ..Default::default()
            };
            let mut output = ctx.run_ui(input, |ui| app.frame_ui(ui));
            output.textures_delta.clear();
            let mut said = Vec::new();
            fn walk(shape: &egui::epaint::Shape, said: &mut Vec<String>) {
                match shape {
                    egui::epaint::Shape::Text(text) => said.push(text.galley.job.text.clone()),
                    egui::epaint::Shape::Vec(shapes) => {
                        shapes.iter().for_each(|shape| walk(shape, said))
                    }
                    _ => {}
                }
            }
            for clipped in &output.shapes {
                walk(&clipped.shape, &mut said);
            }
            said
        };

        assert_eq!(app.settings.milkdrop_screen_hz, 0, "MilkDrop never opened");
        app.screen_hz = 165;
        app.settings.visualizer_fps = 165;
        let mut said = Vec::new();
        for _ in 0..3 {
            said = drawn(&mut app, &ctx);
        }
        assert!(
            said.iter().any(|text| text == "165 fps, your screen"),
            "the dial names the window's screen: {said:?}"
        );

        app.screen_hz = 0;
        app.settings.milkdrop_screen_hz = 144;
        app.settings.visualizer_fps = 144;
        let said = drawn(&mut app, &ctx);
        assert!(
            said.iter().any(|text| text == "144 fps, your screen"),
            "MilkDrop's screen until the window's has said: {said:?}"
        );
        app.backend.shutdown();
        let _ = std::fs::remove_dir_all(root);
    }

    /// Rule: side-panel headers stay on one line at their narrowest width.
    #[test]
    fn the_narrowest_panels_keep_their_headers_on_one_row() {
        let root = std::env::temp_dir().join(format!(
            "spotifast-queue-header-test-{}",
            std::process::id()
        ));
        let dirs = AppDirs {
            config: root.join("config"),
            state: root.join("state"),
            cache: root.join("cache"),
        };
        let ctx = egui::Context::default();
        let waker = crate::backend::Waker::default();
        waker.attach(&ctx);
        let mut app = App::new(
            &waker,
            dirs,
            Settings::default(),
            AppOptions {
                media_controls: false,
                restore_sign_in: false,
                tray: false,
                autostart: false,
            },
        );
        app.attach(&ctx);
        populate(&mut app);
        app.settings.queue_width = crate::theme::SIDE_PANEL_MIN_WIDTH;
        app.settings.lyrics_width = crate::theme::SIDE_PANEL_MIN_WIDTH;
        app.lyrics = Loadable::Loaded(Some(sample_lyrics()));
        app.lyrics_following = false;

        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(1280.0, 800.0),
            )),
            ..Default::default()
        };
        let drawn = |app: &mut App| {
            let mut placed = Vec::new();
            // A panel applies its requested width after the first frame.
            for _ in 0..2 {
                placed.clear();
                let mut output = ctx.run_ui(input.clone(), |ui| app.frame_ui(ui));
                output.textures_delta.clear();
                fn walk(shape: &egui::epaint::Shape, placed: &mut Vec<(String, egui::Rect)>) {
                    match shape {
                        egui::epaint::Shape::Text(text) => {
                            placed.push((text.galley.job.text.clone(), text.visual_bounding_rect()))
                        }
                        egui::epaint::Shape::Vec(shapes) => {
                            shapes.iter().for_each(|shape| walk(shape, placed))
                        }
                        _ => {}
                    }
                }
                for clipped in &output.shapes {
                    walk(&clipped.shape, &mut placed);
                }
            }
            placed
        };
        let assert_same_row = |placed: &[(String, egui::Rect)], left: &str, right: &str| {
            let at = |label: &str| {
                placed
                    .iter()
                    .find(|(text, _)| text == label)
                    .unwrap_or_else(|| panic!("{label} was never drawn: {placed:?}"))
                    .1
            };
            let (left_rect, right_rect) = (at(left), at(right));
            assert!(
                (left_rect.center().y - right_rect.center().y).abs() < 10.0
                    && (left_rect.right() <= right_rect.left()
                        || right_rect.right() <= left_rect.left()),
                "{left} and {right} should share a clear row at minimum width: {left_rect:?} vs {right_rect:?}"
            );
        };

        for (queue, lyrics) in [(false, false), (true, false), (false, true), (true, true)] {
            app.show_queue_panel = queue;
            app.show_lyrics_panel = lyrics;
            let placed = drawn(&mut app);
            if queue {
                assert_same_row(&placed, "Queue", "Recent");
            }
            if lyrics {
                assert_same_row(&placed, "Lyrics", "Follow");
            }
        }
        app.backend.shutdown();
    }

    /// The queue names where the playing song comes from, on one row
    /// with its label: the playlist, or the song a radio is seeded by.
    /// With nothing reported, the row is not drawn.
    #[test]
    fn the_queue_names_where_the_song_plays_from() {
        let root = std::env::temp_dir().join(format!(
            "spotifast-playing-from-test-{}",
            std::process::id()
        ));
        let dirs = AppDirs {
            config: root.join("config"),
            state: root.join("state"),
            cache: root.join("cache"),
        };
        let ctx = egui::Context::default();
        let waker = crate::backend::Waker::default();
        waker.attach(&ctx);
        let mut app = App::new(
            &waker,
            dirs,
            Settings::default(),
            AppOptions {
                media_controls: false,
                restore_sign_in: false,
                tray: false,
                autostart: false,
            },
        );
        app.attach(&ctx);
        populate(&mut app);
        app.show_queue_panel = true;

        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(1280.0, 800.0),
            )),
            ..Default::default()
        };
        let drawn = |app: &mut App| {
            let mut placed = Vec::new();
            // A panel applies its requested width after the first frame.
            for _ in 0..2 {
                placed.clear();
                let mut output = ctx.run_ui(input.clone(), |ui| app.frame_ui(ui));
                output.textures_delta.clear();
                fn walk(shape: &egui::epaint::Shape, placed: &mut Vec<(String, egui::Rect)>) {
                    match shape {
                        egui::epaint::Shape::Text(text) => {
                            placed.push((text.galley.job.text.clone(), text.visual_bounding_rect()))
                        }
                        egui::epaint::Shape::Vec(shapes) => {
                            shapes.iter().for_each(|shape| walk(shape, placed))
                        }
                        _ => {}
                    }
                }
                for clipped in &output.shapes {
                    walk(&clipped.shape, &mut placed);
                }
            }
            placed
        };
        let find = |placed: &[(String, egui::Rect)], label: &str| {
            placed
                .iter()
                .find(|(text, _)| text == label)
                .map(|(_, rect)| *rect)
                .unwrap_or_else(|| panic!("{label} was never drawn: {placed:?}"))
        };

        // One row reads "Now playing from <name>" (28 Dec 2026): the
        // name sits to the right of " from ", which sits to the right of
        // "Now playing". The sidebar draws the same playlist name elsewhere,
        // so look beside the label.
        let beside = |placed: &[(String, egui::Rect)], text: &str| {
            let label = find(placed, " from ");
            let now = placed
                .iter()
                .find(|(drawn, rect)| {
                    drawn == "Now playing"
                        && (rect.center().y - label.center().y).abs() < 10.0
                        && rect.right() <= label.left() + 0.5
                })
                .unwrap_or_else(|| panic!("Now playing was not drawn before from: {placed:?}"));
            assert!(now.1.width() > 0.0);
            placed
                .iter()
                .find(|(drawn, rect)| {
                    drawn == text
                        && (rect.center().y - label.center().y).abs() < 10.0
                        && rect.left() >= label.right()
                })
                .unwrap_or_else(|| panic!("{text} was not drawn beside its label: {placed:?}"));
        };

        // The demo plays the second playlist.
        beside(&drawn(&mut app), "Late night focus");

        // A song radio is named after its song.
        if let Some(remote) = app.remote.as_mut() {
            remote.state.context = Some(Context {
                uri: "spotify:station:track:trk0".into(),
                kind: "station".into(),
            });
        }
        beside(&drawn(&mut app), "Rosewood Radio");

        // Nothing reported, nothing named.
        if let Some(remote) = app.remote.as_mut() {
            remote.state.context = None;
        }
        let placed = drawn(&mut app);
        assert!(
            !placed.iter().any(|(text, _)| text == " from "),
            "without a context the row names nothing"
        );
        find(&placed, "Now playing");
        app.backend.shutdown();
    }

    /// Staged fixture combinations never leave both side panels open,
    /// no matter the surface order: the queue wins.
    #[cfg(feature = "demo")]
    #[test]
    fn demo_surfaces_keep_a_single_panel() {
        for (i, show) in [
            "lyrics,queue",
            "queue,lyrics",
            "lyrics-fullscreen-view,queue",
            "queue,lyrics-fullscreen-view",
        ]
        .iter()
        .enumerate()
        {
            let (_ctx, mut app) = accessible_app(&format!("single-panel-{i}"));
            apply_flags(&mut app, None, Some(show));
            assert!(
                !(app.show_queue_panel && app.show_lyrics_panel),
                "{show} leaves both panels open"
            );
            assert!(app.show_queue_panel, "{show} keeps the queue");
        }
    }

    /// The line being sung sits high in the lyrics, a fifth of the way
    /// down, in the panel and in full screen, so the lines to come fill
    /// the view.
    #[test]
    fn the_sung_line_sits_high_in_the_lyrics() {
        for fullscreen in [false, true] {
            let (ctx, mut app) = accessible_app(&format!("sung-line-{fullscreen}"));
            app.show_lyrics_panel = true;
            app.lyrics_fullscreen = Some(fullscreen);
            app.lyrics = Loadable::Loaded(Some(sample_lyrics()));
            app.lyrics_following = true;
            let remote = app.remote.as_mut().unwrap();
            remote.state.is_playing = false;
            remote.state.progress_ms = Some(106_000);
            let mut centre = None;
            for frame in 0..60 {
                let mut output = ctx.run_ui(
                    egui::RawInput {
                        time: Some(f64::from(frame) / 30.0),
                        screen_rect: Some(egui::Rect::from_min_size(
                            egui::Pos2::ZERO,
                            egui::vec2(1280.0, 800.0),
                        )),
                        ..Default::default()
                    },
                    |ui| app.frame_ui(ui),
                );
                output.textures_delta.clear();
                centre = output.shapes.iter().find_map(|shape| match &shape.shape {
                    egui::Shape::Text(text)
                        if text.galley.job.text == "Somewhere past the county line" =>
                    {
                        Some(text.pos.y + text.galley.size().y / 2.0)
                    }
                    _ => None,
                });
            }
            let centre = centre.expect("the sung line is drawn");
            assert!(
                (60.0..320.0).contains(&centre),
                "fullscreen {fullscreen}: the sung line is at {centre} of 800"
            );
            app.backend.shutdown();
        }
    }

    /// Full screen puts the cover and the lyrics side by side as one centred
    /// group, and a song without words gets its cover alone in the middle.
    #[cfg(feature = "demo")]
    #[test]
    fn full_screen_lyrics_show_the_cover_beside_the_words_or_alone() {
        let find = |shapes: &[egui::epaint::ClippedShape], wanted: &str| {
            shapes.iter().find_map(|shape| match &shape.shape {
                egui::Shape::Text(text) if text.galley.job.text == wanted => {
                    Some(egui::Rect::from_min_size(text.pos, text.galley.size()))
                }
                _ => None,
            })
        };
        for (surface, words) in [
            ("lyrics-fullscreen-view", true),
            ("lyrics-fullscreen-instrumental", false),
        ] {
            let (ctx, mut app) = accessible_app(surface);
            apply_flags(&mut app, None, Some(surface));
            let mut shapes = Vec::new();
            for frame in 0..30 {
                let mut output = ctx.run_ui(
                    egui::RawInput {
                        time: Some(f64::from(frame) / 30.0),
                        screen_rect: Some(egui::Rect::from_min_size(
                            egui::Pos2::ZERO,
                            egui::vec2(1600.0, 900.0),
                        )),
                        ..Default::default()
                    },
                    |ui| app.frame_ui(ui),
                );
                output.textures_delta.clear();
                shapes = output.shapes;
            }
            let lyric = find(&shapes, "Somewhere past the county line");
            let detail = find(&shapes, "No timed lyrics for this track.");
            if words {
                let lyric = lyric.expect("the words are drawn");
                // Right of a cover that starts well in from the left edge.
                assert!(lyric.left() > 600.0, "beside the cover: {lyric:?}");
                assert!(lyric.left() < 1000.0, "the group is centred: {lyric:?}");
            } else {
                assert!(lyric.is_none());
                let detail = detail.expect("why there are no words");
                assert!((detail.center().x - 800.0).abs() < 2.0, "{detail:?}");
            }
            app.backend.shutdown();
        }
    }

    /// The cover moves aside only once there are words: while lyrics load,
    /// and when fetching them failed, it stays in the middle, the failure
    /// with its retry beneath.
    #[cfg(feature = "demo")]
    #[test]
    fn full_screen_lyrics_keep_the_cover_centred_until_there_are_words() {
        let centred = |shapes: &[egui::epaint::ClippedShape], wanted: &str| {
            shapes.iter().any(|shape| match &shape.shape {
                // A centred label anchors at its middle, so measure what is
                // drawn rather than where it starts.
                egui::Shape::Text(text) if text.galley.job.text == wanted => {
                    (shape.shape.visual_bounding_rect().center().x - 800.0).abs() < 3.0
                }
                _ => false,
            })
        };
        for (state, below) in [
            (Loadable::Loading, None),
            (
                Loadable::Failed("Connection interrupted".into()),
                Some("Try again"),
            ),
        ] {
            let (ctx, mut app) = accessible_app("lyrics-centred-while-loading");
            apply_flags(&mut app, None, Some("lyrics-fullscreen-view"));
            app.lyrics = state;
            let mut shapes = Vec::new();
            for frame in 0..10 {
                let mut output = ctx.run_ui(
                    egui::RawInput {
                        time: Some(f64::from(frame) / 30.0),
                        screen_rect: Some(egui::Rect::from_min_size(
                            egui::Pos2::ZERO,
                            egui::vec2(1600.0, 900.0),
                        )),
                        ..Default::default()
                    },
                    |ui| app.frame_ui(ui),
                );
                output.textures_delta.clear();
                shapes = output.shapes;
            }
            assert!(centred(&shapes, "Rosewood"), "the title stays centred");
            if let Some(below) = below {
                assert!(centred(&shapes, below), "{below} under the cover");
            }
            app.backend.shutdown();
        }
    }

    #[test]
    fn fullscreen_lyrics_highlight_preserves_line_layout() {
        let root =
            std::env::temp_dir().join(format!("spotifast-lyrics-layout-{}", std::process::id()));
        let ctx = egui::Context::default();
        let waker = crate::backend::Waker::default();
        waker.attach(&ctx);
        let mut app = App::new(
            &waker,
            AppDirs {
                config: root.join("config"),
                state: root.join("state"),
                cache: root.join("cache"),
            },
            Settings::default(),
            AppOptions {
                media_controls: false,
                restore_sign_in: false,
                tray: false,
                autostart: false,
            },
        );
        app.attach(&ctx);
        populate(&mut app);
        app.show_lyrics_panel = true;
        app.lyrics_fullscreen = Some(false);
        app.lyrics = Loadable::Loaded(Some(sample_lyrics()));
        app.lyrics_following = false;
        // Light differs from the dark palette this view is always drawn in.
        let accent = crate::theme::Palette::light().accent;
        ctx.set_theme(egui::Theme::Light);
        let mut sizes = Vec::new();
        let mut sung = None;
        for (step, position) in [0, 41_000].into_iter().enumerate() {
            let remote = app.remote.as_mut().unwrap();
            remote.state.is_playing = false;
            remote.state.progress_ms = Some(position);
            for frame in 0..30 {
                let input = egui::RawInput {
                    time: Some(step as f64 + f64::from(frame) / 30.0),
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(1280.0, 800.0),
                    )),
                    ..Default::default()
                };
                let mut output = ctx.run_ui(input, |ui| app.frame_ui(ui));
                output.textures_delta.clear();
                if frame == 29 {
                    let line = output
                        .shapes
                        .iter()
                        .find_map(|shape| {
                            if let egui::Shape::Text(text) = &shape.shape
                                && text.galley.job.text
                                    == "Streetlights blinking down the river road"
                            {
                                Some(text.galley.rows.len())
                            } else {
                                None
                            }
                        })
                        .expect("the lyric line is rendered");
                    // A second of the line has been sung: its first words
                    // are painted again in the accent, word by word.
                    if position > 0 {
                        sung = output.shapes.iter().find_map(|shape| match &shape.shape {
                            egui::Shape::Text(text)
                                if text.galley.job.text
                                    == "Streetlights blinking down the river road" =>
                            {
                                text.override_text_color
                            }
                            _ => None,
                        });
                    }
                    sizes.push(line);
                }
            }
        }
        app.backend.shutdown();
        assert_eq!(sizes[0], sizes[1], "highlighting must not rewrap a line");
        assert_eq!(sung, Some(accent), "the sung line takes the theme's accent");
    }

    #[test]
    fn soloist_mode_hides_only_builtin_preferences_and_preserves_them() {
        let (ctx, mut app) = accessible_app("soloist-preferences");
        // A shown row is counted with the query in the page's own search
        // box, which the top bar's search replaces by default.
        app.settings.settings_search_in_topbar = false;
        app.settings.bitrate = 160;
        app.settings.normalisation = false;
        app.settings.audio_cache_mb = 4096;
        for enabled in [true, false] {
            app.settings.soloist_enabled = enabled;
            // Soloist has an Audio quality row of its own, so this looks for
            // the built-in one by what it says.
            let text = settings_text(&ctx, &mut app, "Audio quality");
            assert_eq!(
                text.iter()
                    .any(|label| label == "Higher bitrates use more data and cache space."),
                !enabled,
                "{text:?}"
            );
            for title in [
                "Normalize volume",
                "Autoplay",
                "Gapless playback",
                "Local files",
                "Audio cache",
                "Equalizer",
                "MilkDrop",
                "Player bar visualizer",
            ] {
                let text = settings_text(&ctx, &mut app, title);
                assert_eq!(
                    text.iter().filter(|label| *label == title).count() > 1,
                    !enabled,
                    "{title}: {text:?}"
                );
            }
            for title in [
                "Keep music playing when the window closes",
                "Start with your computer",
            ] {
                let text = settings_text(&ctx, &mut app, title);
                assert!(
                    text.iter().filter(|label| *label == title).count() > 1,
                    "{title}: {text:?}"
                );
            }
        }
        assert_eq!(app.settings.bitrate, 160);
        assert!(!app.settings.normalisation);
        assert_eq!(app.settings.audio_cache_mb, 4096);
        app.backend.shutdown();
    }

    #[test]
    fn soloist_activity_offers_authorization_for_missing_or_empty_results() {
        let (ctx, mut app) = accessible_app("soloist-activity-access");
        app.settings.soloist_enabled = true;
        app.local_ready = false;
        app.local_playback = crate::backend::LocalPlayback::Unavailable;
        for results in [
            Loadable::NotLoaded,
            Loadable::Failed("no session".into()),
            Loadable::Loaded(Vec::new()),
        ] {
            app.friends = results;
            view_frame(&ctx, &mut app, vec![], crate::ui::friends::side_panel);
            let text = view_frame(&ctx, &mut app, vec![], crate::ui::friends::side_panel);
            assert!(text.iter().any(|(s, _)| s == "Authorize"), "{text:?}");
            assert!(
                text.iter()
                    .any(|(s, _)| s == "Connect Spotify to see listening activity."),
                "{text:?}"
            );
        }
        app.backend.shutdown();
    }

    #[test]
    fn routed_soloist_shows_only_supported_audio_controls() {
        let (ctx, mut app) = accessible_app("soloist-processing");
        // A shown row is counted with the query in the page's own search
        // box, which the top bar's search replaces by default.
        app.settings.settings_search_in_topbar = false;
        app.settings.soloist_enabled = true;
        app.soloist_audio = true;
        for title in ["Equalizer", "MilkDrop", "Player bar visualizer"] {
            let text = settings_text(&ctx, &mut app, title);
            // Windows can observe the owned process but cannot apply EQ to
            // its audible output. Keep the visualizers without promising EQ.
            let supported = title != "Equalizer" || !cfg!(target_os = "windows");
            assert_eq!(
                text.iter().filter(|label| *label == title).count() > 1,
                supported,
                "{title}: {text:?}"
            );
        }
        for title in ["Normalize volume", "Local files", "Audio cache"] {
            let text = settings_text(&ctx, &mut app, title);
            assert_eq!(
                text.iter().filter(|label| *label == title).count(),
                1,
                "{title}: {text:?}"
            );
        }
        app.soloist_audio = false;
        assert!(!app.audio_processing_available());
        assert!(!app.visualizers_available());
        app.backend.shutdown();
    }

    #[cfg(feature = "demo")]
    #[test]
    fn soloist_drives_the_media_player_skin_visualizer() {
        let (_ctx, mut app) = accessible_app("soloist-skin-visualizer");
        app.backend.set_offline(true);
        apply_flags(&mut app, None, Some("soloist-playing,devices"));
        assert!(app.targets_own_soloist());
        assert!(!app.now_playing().unwrap().local);
        app.settings.vis = crate::settings::VisMode::Scope;
        app.winamp.tap.push(&demo_sound(), 1.0);
        // Soloist's captured sound reaches the skin like the player bar's.
        app.soloist_audio = true;
        assert!(crate::ui::winamp::skin_effect_moving(&mut app));
        // Without the capture there is nothing to show.
        app.soloist_audio = false;
        assert!(!crate::ui::winamp::skin_effect_moving(&mut app));
        app.backend.shutdown();
    }

    #[test]
    fn soloist_keeps_spotify_feature_authorization_available() {
        use crate::backend::LocalPlayback;
        let (ctx, mut app) = accessible_app("soloist-spotify-access");
        app.settings.soloist_enabled = true;
        app.selected_device = Some("own-soloist".into());
        app.local_ready = false;
        app.local_playback = LocalPlayback::Unavailable;
        for query in ["Spotify access", "lyrics", "activity", "Made for you"] {
            let text = settings_text(&ctx, &mut app, query);
            assert!(text.iter().any(|s| s == "Spotify access"), "{text:?}");
            assert!(text.iter().any(|s| s == "Authorize"), "{text:?}");
        }
        for (state, label, can_authorize) in [
            (LocalPlayback::Unavailable, "Authorize", true),
            (LocalPlayback::Failed("expired".into()), "Try again", true),
            (
                LocalPlayback::Authorizing,
                "Finish authorizing in your browser.",
                false,
            ),
            (LocalPlayback::Connecting, "Connecting to Spotify…", false),
            (
                LocalPlayback::WaitingForNetwork,
                "Waiting for network…",
                false,
            ),
            (
                LocalPlayback::Ready {
                    device_id: "built-in".into(),
                },
                "Connected",
                false,
            ),
        ] {
            app.local_playback = state;
            settings_text(&ctx, &mut app, "Spotify access");
            let text = view_frame(&ctx, &mut app, vec![], crate::ui::settings::show);
            let pos = text
                .iter()
                .find(|(s, _)| s == label)
                .expect(label)
                .1
                .center();
            app.actions.clear();
            view_frame(
                &ctx,
                &mut app,
                vec![
                    egui::Event::PointerMoved(pos),
                    egui::Event::PointerButton {
                        pos,
                        button: egui::PointerButton::Primary,
                        pressed: true,
                        modifiers: egui::Modifiers::NONE,
                    },
                    egui::Event::PointerButton {
                        pos,
                        button: egui::PointerButton::Primary,
                        pressed: false,
                        modifiers: egui::Modifiers::NONE,
                    },
                ],
                crate::ui::settings::show,
            );
            assert_eq!(
                app.actions
                    .iter()
                    .any(|a| matches!(a, Action::EnablePlayback)),
                can_authorize
            );
            assert!(
                !app.actions
                    .iter()
                    .any(|a| matches!(a, Action::UseBuiltInPlayer | Action::SetSoloist(false)))
            );
            assert!(app.settings.soloist_enabled);
            assert_eq!(app.selected_device.as_deref(), Some("own-soloist"));
        }
        app.settings.soloist_enabled = false;
        let text = settings_text(&ctx, &mut app, "lyrics");
        assert!(!text.iter().any(|s| s == "Spotify access"));
        app.backend.shutdown();
    }

    #[cfg(feature = "demo")]
    #[test]
    fn soloist_local_presentation_keeps_remote_routing_and_other_devices() {
        use egui::accesskit::Role;
        let (ctx, mut app) = accessible_app("soloist-local-ui");
        app.backend.set_offline(true);
        apply_flags(&mut app, None, Some("soloist-playing,devices"));
        // A matching name is not proof that a player belongs to this process.
        app.devices.push(Device {
            id: Some("someone-elses-soloist".into()),
            name: "Sirensong Soloist (12345678)".into(),
            kind: "speaker".into(),
            ..Default::default()
        });
        accessible_frame(&ctx, &mut app, vec![]);
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        accessible_node(&tree, "This computer", Role::Button);
        accessible_node(&tree, "Sirensong Soloist (12345678)", Role::Button);
        assert!(!tree.nodes.iter().any(|(_, n)| n.label().is_some_and(|s| {
            s.starts_with("Playing on") || s == "Sirensong (this computer)" || s == "Audio output"
        })));
        assert!(app.targets_own_soloist());
        assert!(
            matches!(app.target(), crate::app::Target::Remote(Some(id)) if id == "demo-soloist")
        );
        assert!(
            !app.now_playing().unwrap().local,
            "Soloist cannot inherit the built-in audio/queue capabilities"
        );

        app.soloist_audio = true;
        assert!(app.visualizer_sounding(app.now_playing().as_ref()));
        assert_eq!(app.visualizer_lag(), 0);
        app.selected_device = Some("someone-elses-soloist".into());
        app.remote.as_mut().unwrap().state.device = app.devices.last().cloned();
        assert!(!app.visualizer_sounding(app.now_playing().as_ref()));
        assert_eq!(app.visualizer_lag(), crate::vis::LAG);
        accessible_frame(&ctx, &mut app, vec![]);
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        assert!(!app.targets_own_soloist());
        accessible_node(
            &tree,
            "Playing on Sirensong Soloist (12345678)",
            Role::Button,
        );

        app.apply(Action::SetSoloist(false), &ctx);
        accessible_frame(&ctx, &mut app, vec![]);
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        accessible_node(&tree, "Sirensong (this computer)", Role::Button);
        accessible_node(&tree, "Audio output", Role::Button);
        app.backend.shutdown();
    }

    #[cfg(feature = "demo")]
    #[test]
    fn soloist_ready_card_keeps_details_visible_and_can_switch_back() {
        if !crate::soloist::install::supported() {
            return;
        }
        use egui::accesskit::{Action as AccessibleAction, Role};
        let (ctx, mut app) = accessible_app("soloist-compact-card");
        app.backend.set_offline(true);
        apply_flags(&mut app, None, Some("soloist-ready"));
        let text = settings_text(&ctx, &mut app, "Spotify Soloist");
        assert!(text.iter().any(|s| s == "Ready on this computer."));
        assert!(text.iter().any(|s| s.starts_with("1.3.10, good until")));
        assert!(text.iter().any(|s| s == "Audio quality"));
        assert!(text.iter().any(|s| s == "Spotify access"));
        assert!(
            !text
                .iter()
                .any(|s| s == "Details" || s.contains("12345678"))
        );
        assert!(text.iter().any(|s| s == "Setup, privacy and limitations"));
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        let off = accessible_node(&tree, "Turn off", Role::Button);
        accessible_frame(
            &ctx,
            &mut app,
            vec![accessible_action(off, AccessibleAction::Click, None)],
        );
        assert!(!app.settings.soloist_enabled);
        assert!(matches!(app.soloist_status, crate::soloist::Status::Off));
        app.backend.shutdown();
    }

    #[cfg(feature = "demo")]
    #[test]
    fn connection_status_centers_the_spinner_and_translated_label_together() {
        use clap::ValueEnum;
        for &locale in crate::i18n::Locale::value_variants() {
            for (flag, message) in [
                ("connecting", "Connecting to Spotify…"),
                ("soloist-verifying", "Verifying Soloist…"),
            ] {
                let (ctx, mut app) = accessible_app("loading-status-centered");
                app.backend.set_offline(true);
                apply_flags(&mut app, None, Some(flag));
                app.locale = locale;
                for width in [760.0, 1280.0] {
                    let texts = view_frame_sized(
                        &ctx,
                        &mut app,
                        vec![],
                        App::frame_ui,
                        egui::vec2(width, 900.0),
                    );
                    let label = &texts
                        .iter()
                        .find(|(text, _)| *text == crate::i18n::gettext(locale, message))
                        .expect("connection status drawn")
                        .1;
                    let gap = ctx.style_of(egui::Theme::Dark).spacing.item_spacing.x;
                    let group_left = label.left() - 18.0 - gap;
                    let center = (group_left + label.right()) / 2.0;
                    assert!(
                        (center - width / 2.0).abs() < 1.0,
                        "{locale:?} {flag} at {width}: status centered at {center}"
                    );
                }
                app.backend.shutdown();
            }
        }
    }

    #[cfg(feature = "demo")]
    #[test]
    fn soloist_verification_uses_the_sign_in_loading_screen() {
        let (ctx, mut app) = accessible_app("soloist-verifying");
        app.backend.set_offline(true);
        apply_flags(&mut app, None, Some("soloist-verifying"));
        app.open(Page::Home);
        accessible_frame(&ctx, &mut app, vec![]);
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        let texts = view_frame_sized(
            &ctx,
            &mut app,
            vec![],
            App::frame_ui,
            egui::vec2(1280.0, 800.0),
        );
        assert!(texts.iter().any(|(text, _)| text == "Verifying Soloist…"));
        assert!(
            texts
                .iter()
                .any(|(text, _)| text == "A native Spotify client.")
        );
        assert!(
            !tree
                .nodes
                .iter()
                .any(|(_, node)| node.label() == Some("Next"))
        );
        assert!(
            !tree
                .nodes
                .iter()
                .any(|(_, node)| node.label() == Some("Set up Soloist")),
            "waiting is no way into setup, which a saved session would remember"
        );
        assert_eq!(
            app.soloist_onboarding,
            crate::settings::SoloistOnboarding::Complete
        );
        app.backend.shutdown();
    }

    #[cfg(feature = "demo")]
    #[test]
    fn soloist_setup_is_the_first_screen_and_the_builtin_exit_works_during_pairing() {
        if !crate::soloist::install::supported() {
            return;
        }
        use crate::settings::SoloistOnboarding;
        use egui::accesskit::{Action as AccessibleAction, Role};
        let (ctx, mut app) = accessible_app("soloist-welcome");
        apply_flags(&mut app, None, Some("soloist-welcome"));
        accessible_frame(&ctx, &mut app, vec![]);
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        let setup = accessible_node(&tree, "Set up Soloist", Role::Button);
        accessible_node(&tree, "Use the built-in player", Role::Link);
        accessible_frame(
            &ctx,
            &mut app,
            vec![accessible_action(setup, AccessibleAction::Click, None)],
        );
        assert_eq!(app.soloist_onboarding, SoloistOnboarding::Setup);
        assert!(
            !app.settings.soloist_enabled,
            "choosing setup does not download without a key"
        );
        apply_flags(&mut app, None, Some("soloist-pairing"));
        accessible_frame(&ctx, &mut app, vec![]);
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        let builtin = accessible_node(&tree, "Use the built-in player", Role::Link);
        accessible_frame(
            &ctx,
            &mut app,
            vec![accessible_action(builtin, AccessibleAction::Click, None)],
        );
        assert!(!app.settings.soloist_enabled);
        assert_eq!(app.soloist_onboarding, SoloistOnboarding::Complete);
        app.backend.shutdown();
    }

    #[cfg(feature = "demo")]
    #[test]
    fn soloist_pairing_focuses_on_the_instruction_and_exact_device_name() {
        if !crate::soloist::install::supported() {
            return;
        }
        for light in [false, true] {
            for size in [egui::vec2(760.0, 720.0), egui::vec2(1240.0, 800.0)] {
                for (flag, title, instruction, waiting) in [
                    (
                        "soloist-pairing",
                        "Choose Soloist in Spotify",
                        "Open its list of devices and choose:",
                        "Waiting for Spotify…",
                    ),
                    (
                        "soloist-verifying",
                        "Almost there",
                        "Soloist is connected. Spotify is confirming it's on your account.",
                        "Verifying Soloist…",
                    ),
                ] {
                    let (ctx, mut app) = accessible_app("soloist-pairing-hierarchy");
                    app.backend.set_offline(true);
                    apply_flags(
                        &mut app,
                        None,
                        Some(&format!(
                            "soloist-onboarding,{flag}{}",
                            if light { ",light" } else { "" }
                        )),
                    );
                    for _ in 0..3 {
                        view_frame_sized(&ctx, &mut app, vec![], App::frame_ui, size);
                    }
                    let text = view_frame_sized(&ctx, &mut app, vec![], App::frame_ui, size);
                    let bounds = |label: &str| {
                        text.iter()
                            .find(|(s, _)| s == label)
                            .unwrap_or_else(|| panic!("missing {label}: {text:?}"))
                            .1
                    };
                    let title = bounds(title);
                    let instruction = bounds(instruction);
                    let device = bounds("Sirensong Soloist (12345678)");
                    let status = bounds(waiting);
                    let fallback = bounds("Use the built-in player");
                    assert!(title.bottom() < instruction.top());
                    assert!(instruction.bottom() < device.top());
                    assert!(device.bottom() < status.top());
                    assert!(status.bottom() < fallback.top(), "fallback outside card");
                    for rect in [title, instruction, device, status, fallback] {
                        assert!(
                            rect.left() >= 0.0
                                && rect.right() <= size.x
                                && rect.top() >= 0.0
                                && rect.bottom() <= size.y,
                            "{rect:?} in {size:?}"
                        );
                    }
                    for unwanted in [
                        "Listen with Spotify Soloist",
                        "Setup, privacy and limitations",
                        "Spotify manages audio quality.",
                        "Start listening",
                    ] {
                        assert!(!text.iter().any(|(s, _)| s == unwanted), "{unwanted}");
                    }
                    assert!(!text.iter().any(|(s, _)| s.starts_with("Version ")));
                    let tree = accessible_frame(&ctx, &mut app, vec![]);
                    accessible_node(
                        &tree,
                        "Use the built-in player",
                        egui::accesskit::Role::Link,
                    );
                    app.backend.shutdown();
                }
            }
        }
    }

    #[cfg(feature = "demo")]
    #[test]
    fn soloist_pairing_wraps_a_long_device_name_without_hiding_it() {
        if !crate::soloist::install::supported() {
            return;
        }
        let (ctx, mut app) = accessible_app("soloist-long-device");
        app.backend.set_offline(true);
        apply_flags(&mut app, None, Some("soloist-onboarding,soloist-pairing"));
        let name = "Sirensong Soloist on the living room computer (12345678)";
        app.soloist_status = crate::soloist::Status::Pairing {
            name: name.into(),
            version: "test".into(),
        };
        let size = egui::vec2(760.0, 520.0);
        for _ in 0..3 {
            view_frame_sized(&ctx, &mut app, vec![], App::frame_ui, size);
        }
        let mut output = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
                ..Default::default()
            },
            |ui| app.frame_ui(ui),
        );
        output.textures_delta.clear();
        let text = output
            .shapes
            .iter()
            .find_map(|shape| match &shape.shape {
                egui::Shape::Text(text) if text.galley.job.text == name => Some(text),
                _ => None,
            })
            .expect("complete device name drawn");
        assert!(!text.galley.elided);
        assert!(text.galley.rows.len() > 1);
        let rect = text.galley.rect.translate(text.pos.to_vec2());
        assert!(rect.left() >= 0.0 && rect.right() <= size.x && rect.bottom() <= size.y);
        app.backend.shutdown();
    }

    #[cfg(feature = "demo")]
    #[test]
    fn soloist_verified_setup_offers_one_primary_action() {
        if !crate::soloist::install::supported() {
            return;
        }
        use egui::accesskit::{Action as AccessibleAction, Role};
        let (ctx, mut app) = accessible_app("soloist-ready-step");
        app.backend.set_offline(true);
        apply_flags(&mut app, None, Some("soloist-onboarding,soloist-ready"));
        accessible_frame(&ctx, &mut app, vec![]);
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        let start = accessible_node(&tree, "Start listening", Role::Button);
        accessible_node(&tree, "Use the built-in player", Role::Link);
        assert_eq!(
            tree.nodes
                .iter()
                .filter(|(_, n)| n.role() == Role::Button && n.label() == Some("Start listening"))
                .count(),
            1
        );
        let text = view_frame_sized(
            &ctx,
            &mut app,
            vec![],
            App::frame_ui,
            egui::vec2(760.0, 520.0),
        );
        assert!(text.iter().any(|(s, _)| s == "Ready to listen"));
        assert!(!text.iter().any(|(s, _)| s.starts_with("Version ")
            || s == "Updates automatically."
            || s == "Setup, privacy and limitations"));
        accessible_frame(
            &ctx,
            &mut app,
            vec![accessible_action(start, AccessibleAction::Click, None)],
        );
        assert_eq!(
            app.soloist_onboarding,
            crate::settings::SoloistOnboarding::Complete
        );
        app.backend.shutdown();
    }

    #[test]
    fn soloist_can_be_enabled_again_without_pasting_the_saved_key() {
        if !crate::soloist::install::supported() {
            return;
        }
        use egui::accesskit::{Action as AccessibleAction, Role};
        let (ctx, mut app) = accessible_app("soloist-saved-key");
        app.backend.set_offline(true);
        app.open(Page::Settings);
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        let button = accessible_node(&tree, "Set up Soloist", Role::Button);
        accessible_frame(
            &ctx,
            &mut app,
            vec![accessible_action(button, AccessibleAction::Click, None)],
        );
        assert!(app.settings.soloist_enabled);
        assert!(app.soloist_key.is_empty());
        assert!(matches!(
            app.soloist_status,
            crate::soloist::Status::Starting
        ));
        assert_eq!(app.soloist_view(), crate::app::SoloistView::Setup);
        app.backend.shutdown();
    }

    /// Someone who finished setup keeps the app when Soloist stops, with the
    /// message and one way forward over it, and no key field (the page this
    /// used to be).
    #[cfg(feature = "demo")]
    #[test]
    fn a_stopped_soloist_offers_try_again_over_the_app() {
        if !crate::soloist::install::supported() {
            return;
        }
        use egui::accesskit::{Action as AccessibleAction, Role};
        let (ctx, mut app) = accessible_app("soloist-stopped-banner");
        app.backend.set_offline(true);
        apply_flags(&mut app, None, Some("soloist-error,soloist-home"));
        accessible_frame(&ctx, &mut app, vec![]);
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        assert_eq!(app.soloist_view(), crate::app::SoloistView::App);
        accessible_node(&tree, "Back", Role::Button);
        accessible_node(&tree, "Use the built-in player", Role::Button);
        assert!(
            !tree
                .nodes
                .iter()
                .any(|(_, node)| node.label() == Some("Download Soloist"))
        );
        let retry = accessible_node(&tree, "Try again", Role::Button);
        accessible_frame(
            &ctx,
            &mut app,
            vec![accessible_action(retry, AccessibleAction::Click, None)],
        );
        assert!(matches!(
            app.soloist_status,
            crate::soloist::Status::Starting
        ));
        app.backend.shutdown();
    }

    /// While Spotifast restarts the player there is nothing to press.
    #[cfg(feature = "demo")]
    #[test]
    fn a_reconnecting_soloist_asks_for_nothing() {
        let (ctx, mut app) = accessible_app("soloist-reconnecting-banner");
        app.backend.set_offline(true);
        apply_flags(&mut app, None, Some("soloist-reconnecting,soloist-home"));
        accessible_frame(&ctx, &mut app, vec![]);
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        assert!(
            !tree
                .nodes
                .iter()
                .any(|(_, node)| node.label() == Some("Try again"))
        );
        let text = view_frame_sized(
            &ctx,
            &mut app,
            vec![],
            App::frame_ui,
            egui::vec2(1180.0, 800.0),
        );
        assert!(text.iter().any(|(s, _)| s == "Reconnecting Soloist…"));
        app.backend.shutdown();
    }

    /// Setup says how far along it is, and a key that cannot be one never
    /// gets as far as the button (#1137 thought that button was dead).
    #[cfg(feature = "demo")]
    #[test]
    fn soloist_setup_shows_its_step_and_guards_the_key() {
        if !crate::soloist::install::supported() {
            return;
        }
        let (ctx, mut app) = accessible_app("soloist-key-step");
        app.backend.set_offline(true);
        apply_flags(&mut app, None, Some("soloist-onboarding,soloist-setup"));
        let size = egui::vec2(640.0, 800.0);
        for key in ["", "has a space"] {
            app.soloist_key = key.into();
            view_frame_sized(&ctx, &mut app, vec![], App::frame_ui, size);
            let text = view_frame_sized(&ctx, &mut app, vec![], App::frame_ui, size);
            assert!(text.iter().any(|(s, _)| s == "Step 1 of 3"));
            assert_eq!(
                text.iter()
                    .any(|(s, _)| s == "That doesn't look like a Soloist key."),
                !key.is_empty(),
            );
        }
        app.backend.shutdown();
    }

    /// Long translations stay inside the card at the narrowest window.
    #[cfg(feature = "demo")]
    #[test]
    fn soloist_setup_fits_narrow_windows_in_every_language() {
        use clap::ValueEnum;
        if !crate::soloist::install::supported() {
            return;
        }
        for &locale in crate::i18n::Locale::value_variants() {
            for flag in [
                "soloist-welcome",
                "soloist-pairing",
                "soloist-error",
                "soloist-bad-build",
            ] {
                let (ctx, mut app) = accessible_app("soloist-narrow");
                app.backend.set_offline(true);
                apply_flags(&mut app, None, Some(&format!("soloist-onboarding,{flag}")));
                app.locale = locale;
                let size = egui::vec2(640.0, 800.0);
                view_frame_sized(&ctx, &mut app, vec![], App::frame_ui, size);
                let text = view_frame_sized(&ctx, &mut app, vec![], App::frame_ui, size);
                for (label, rect) in &text {
                    assert!(
                        rect.left() >= 0.0 && rect.right() <= size.x,
                        "{locale:?} {flag}: {label} at {rect:?}"
                    );
                }
                app.backend.shutdown();
            }
        }
    }

    #[test]
    fn soloist_setup_states_render_in_both_themes() {
        let (ctx, mut app) = accessible_app("soloist");
        app.open(Page::Settings);
        for dark in [false, true] {
            app.settings.theme = if dark {
                crate::settings::ThemeChoice::Dark
            } else {
                crate::settings::ThemeChoice::Light
            };
            for status in [
                crate::soloist::Status::Off,
                crate::soloist::Status::NeedsKey,
                crate::soloist::Status::Downloading {
                    received: 5,
                    total: 10,
                },
                crate::soloist::Status::Pairing {
                    name: "Sirensong Soloist (12345678)".into(),
                    version: "1.3".into(),
                },
                crate::soloist::Status::Ready {
                    name: "Sirensong Soloist (12345678)".into(),
                    version: "1.3".into(),
                    expires: crate::soloist::install::now() + 86400,
                },
                crate::soloist::Status::Failed(crate::soloist::Failure::Stopped),
            ] {
                app.soloist_status = status;
                frame(&ctx, &mut app);
            }
        }
    }

    /// Every page, panel, and dialog lays out without panicking.
    #[test]
    fn every_surface_renders_headless() {
        let root =
            std::env::temp_dir().join(format!("spotifast-render-test-{}", std::process::id()));
        let dirs = AppDirs {
            config: root.join("config"),
            state: root.join("state"),
            cache: root.join("cache"),
        };
        let ctx = egui::Context::default();
        let waker = crate::backend::Waker::default();
        waker.attach(&ctx);
        let mut app = App::new(
            &waker,
            dirs,
            Settings::default(),
            AppOptions {
                media_controls: false,
                restore_sign_in: false,
                tray: false,
                autostart: false,
            },
        );
        app.attach(&ctx);
        populate(&mut app);
        // These frames never advance the clock or take pictures.
        app.reveal_theme_changes = false;

        let pages = [
            Page::Home,
            Page::TopSongs,
            Page::Search,
            Page::LikedSongs,
            Page::Albums,
            Page::Artists,
            Page::Podcasts,
            Page::Episodes,
            Page::Playlist("pl1".into()),
            Page::Playlist("missing".into()),
            Page::Album("alb0".into()),
            Page::Artist("art0".into()),
            Page::Show("sh0".into()),
            Page::Queue,
            Page::Settings,
        ];
        for page in pages {
            app.open(page.clone());
            for _ in 0..3 {
                frame(&ctx, &mut app);
            }
            assert_eq!(app.page(), &page);
        }
        app.settings.sidebar_visible = false;
        frame(&ctx, &mut app);
        app.settings.sidebar_visible = true;
        app.show_queue_panel = true;
        app.show_devices = true;
        frame(&ctx, &mut app);
        // Draw the Playing next section with a manual queue row.
        if let Loadable::Loaded(queue) = &app.queue
            && let Some(first) = queue.queue.first()
        {
            app.manual_queue = vec![first.uri().to_string()];
        }
        frame(&ctx, &mut app);
        app.manual_queue.clear();
        app.lyrics_uri = app.now_playing().map(|now| now.uri);
        app.lyrics = Loadable::Loaded(Some(sample_lyrics()));
        app.show_lyrics_panel = true;
        frame(&ctx, &mut app);
        app.lyrics_fullscreen = Some(false);
        frame(&ctx, &mut app);
        app.lyrics_fullscreen = None;
        app.show_lyrics_panel = false;
        for dialog in [
            Dialog::Shortcuts,
            Dialog::CreatePlaylist {
                name: "x".into(),
                public: true,
                add_uris: vec![],
                into: None,
            },
            Dialog::EditPlaylist {
                cover: Default::default(),
                id: "pl1".into(),
                name: "x".into(),
                description: String::new(),
                public: Some(false),
            },
            Dialog::ConfirmDeletePlaylist {
                id: "pl1".into(),
                name: "x".into(),
                owned: true,
            },
            Dialog::ConfirmPlaylistDuplicates {
                position: None,
                playlist_id: "pl1".into(),
                playlist_name: "x".into(),
                items: vec![PlayableItem::Track(track(1))],
                duplicate_uris: vec!["spotify:track:trk1".into()],
            },
            Dialog::ConfirmDeleteFromBin {
                key: "pl1-1".into(),
                id: "pl1".into(),
                name: "x".into(),
            },
            Dialog::ConfirmEmptyBin {
                keys: vec!["a-1".into(), "b-1".into(), "c-1".into()],
                restoring: 1,
            },
            Dialog::ConfirmEmptyBin {
                keys: vec![],
                restoring: 2,
            },
            Dialog::ConfirmBinPrune { count: 2 },
            Dialog::RestoreAsNew {
                key: "pl1-1".into(),
                id: "pl1".into(),
                name: "x".into(),
                local: 2,
            },
        ] {
            app.dialog = Some(dialog);
            frame(&ctx, &mut app);
        }
        app.settings.theme = crate::settings::ThemeChoice::Light;
        app.actions.push(Action::SettingsChanged);
        app.open(Page::Home);
        for _ in 0..3 {
            frame(&ctx, &mut app);
        }
        assert!(!app.palette.dark);
        app.lyrics_fullscreen = Some(false);
        frame(&ctx, &mut app);
        app.backend.shutdown();
        let _ = std::fs::remove_dir_all(root);
    }

    /// Virtual queue rows and library cards still draw a long list, and the
    /// library still asks for the next page when the end is near.
    #[test]
    fn a_long_virtual_queue_and_library_still_draw() {
        let root =
            std::env::temp_dir().join(format!("spotifast-virtual-long-{}", std::process::id()));
        let dirs = AppDirs {
            config: root.join("config"),
            state: root.join("state"),
            cache: root.join("cache"),
        };
        let ctx = egui::Context::default();
        let waker = crate::backend::Waker::default();
        waker.attach(&ctx);
        let mut app = App::new(
            &waker,
            dirs,
            Settings::default(),
            AppOptions {
                media_controls: false,
                restore_sign_in: false,
                tray: false,
                autostart: false,
            },
        );
        app.attach(&ctx);
        populate(&mut app);
        if let Loadable::Loaded(queue) = &mut app.queue {
            let seed = queue.queue.clone();
            queue.queue = seed.iter().cloned().cycle().take(200).collect();
            app.manual_queue = queue
                .queue
                .iter()
                .take(80)
                .map(|item| item.uri().to_string())
                .collect();
        }
        app.show_queue_panel = true;
        for _ in 0..3 {
            frame(&ctx, &mut app);
        }
        app.library.albums.items = (0..80)
            .map(|index| SavedAlbum {
                added_at: None,
                album: album(index % 8),
            })
            .collect();
        app.library.albums.next_offset = Some(80);
        app.library.albums.loaded_once = true;
        app.open(Page::Albums);
        app.actions.clear();
        for _ in 0..3 {
            frame(&ctx, &mut app);
        }
        app.backend.shutdown();
        let _ = std::fs::remove_dir_all(root);
    }

    /// A drag in flight renders, and releasing it over an owned playlist
    /// row lands in the same add-to-playlist plumbing the row menu uses.
    #[test]
    fn dropping_selected_songs_on_a_sidebar_playlist_adds_them_all() {
        drop_songs_on_sidebar(2);
    }

    #[test]
    fn dropping_a_song_on_a_sidebar_playlist_adds_it() {
        drop_songs_on_sidebar(1);
    }

    fn drop_songs_on_sidebar(count: usize) {
        let root = std::env::temp_dir().join(format!(
            "spotifast-drag-test-{}-{count}",
            std::process::id()
        ));
        let dirs = AppDirs {
            config: root.join("config"),
            state: root.join("state"),
            cache: root.join("cache"),
        };
        let ctx = egui::Context::default();
        let waker = crate::backend::Waker::default();
        waker.attach(&ctx);
        let mut app = App::new(
            &waker,
            dirs,
            Settings::default(),
            AppOptions {
                media_controls: false,
                restore_sign_in: false,
                tray: false,
                autostart: false,
            },
        );
        app.attach(&ctx);
        populate(&mut app);
        app.library
            .playlists
            .get_mut()
            .expect("the demo library")
            .retain(|playlist| playlist.id == "pl1");
        app.open(Page::Playlist("pl1".into()));
        for _ in 0..3 {
            frame(&ctx, &mut app);
        }
        let before = app.playlist_pages["pl1"].items.items.len();
        let mut dragged = vec![
            PlayableItem::Track(Track {
                id: Some("not-in-demo-playlists".into()),
                uri: "spotify:track:not-in-demo-playlists".into(),
                name: "A new song".into(),
                ..Default::default()
            }),
            PlayableItem::Track(Track {
                id: Some("also-not-in-demo-playlists".into()),
                uri: "spotify:track:also-not-in-demo-playlists".into(),
                name: "Another new song".into(),
                ..Default::default()
            }),
        ];

        dragged.truncate(count);

        // Sweep a held track down the sidebar; somewhere along the sweep
        // the pointer crosses an owned playlist row, and releasing there
        // must mark the playlist edit busy through the existing plumbing.
        // Where exactly the rows sit depends on the loaded fonts, so the
        // sweep does not hardcode a row position.
        let mut dropped = false;
        for step in 0..40 {
            let pos = egui::pos2(120.0, 120.0 + step as f32 * 15.0);
            egui::DragAndDrop::set_payload(
                &ctx,
                DragTrack {
                    title: "A new song".into(),
                    image: None,
                    items: dragged.clone(),
                    from: None,
                    source_playlist: None,
                },
            );
            frame_events(&ctx, &mut app, vec![egui::Event::PointerMoved(pos)]);
            frame_events(
                &ctx,
                &mut app,
                vec![egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: egui::Modifiers::NONE,
                }],
            );
            assert!(!egui::DragAndDrop::has_any_payload(&ctx));
            if app.playlist_busy {
                dropped = true;
                break;
            }
        }
        assert!(dropped, "no sweep position landed on an owned playlist row");
        assert_eq!(app.playlist_pages["pl1"].items.items.len(), before + count);
        assert_eq!(
            app.playlist_pages["pl1"].items.items[before..]
                .iter()
                .map(|row| row.playable().unwrap().uri())
                .collect::<Vec<_>>(),
            dragged.iter().map(PlayableItem::uri).collect::<Vec<_>>()
        );
        app.backend.shutdown();
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn selecting_album_rows_then_dragging_to_a_playlist_copies_display_order() {
        use egui::accesskit::Role;
        for compact in [false, true] {
            for sorted in [false, true] {
                let (ctx, mut app) =
                    accessible_app(&format!("album-selection-drag-{compact}-{sorted}"));
                app.settings.tracklist_compact = compact;
                let source = Page::Album("alb0".into());
                app.open(source.clone());
                let tracks = &mut app.album_pages.get_mut("alb0").unwrap().tracks;
                tracks.items.truncate(3);
                for (index, name) in ["Charlie", "Bravo", "Alpha"].iter().enumerate() {
                    tracks.items[index].name = name.to_string();
                    tracks.items[index].uri = format!("spotify:track:source{index}");
                    tracks.items[index].id = Some(format!("source{index}"));
                }
                tracks.total = Some(3);
                tracks.next_offset = None;
                tracks.revision += 1;
                if sorted {
                    app.table_sorts.insert(
                        source.clone(),
                        crate::model::TableSort {
                            column: crate::model::SortColumn::Title,
                            ascending: true,
                        },
                    );
                }
                let draw = |app: &mut App, mut events: Vec<egui::Event>, modifiers| {
                    events.insert(0, egui::Event::ModifiersChanged(modifiers));
                    accessible_frame(&ctx, app, events)
                };
                draw(&mut app, vec![], egui::Modifiers::NONE);
                let tree = draw(&mut app, vec![], egui::Modifiers::NONE);
                let row = |name: &str| {
                    let prefix = format!("Play {name},");
                    let bounds = tree
                        .nodes
                        .iter()
                        .find(|(_, node)| {
                            node.role() == Role::Button
                                && node.label().is_some_and(|label| label.starts_with(&prefix))
                        })
                        .unwrap()
                        .1
                        .bounds()
                        .unwrap();
                    egui::pos2(bounds.x0 as f32 + 130.0, bounds.y0 as f32 + 8.0)
                };
                let first = row(if sorted { "Alpha" } else { "Charlie" });
                let last = row(if sorted { "Charlie" } else { "Alpha" });
                // Pick in reverse order, using Cmd on macOS or Ctrl elsewhere.
                draw(
                    &mut app,
                    pointer_click(last, egui::PointerButton::Primary),
                    egui::Modifiers::NONE,
                );
                assert_eq!(
                    app.picked_rows(&source)
                        .map(|rows| rows.iter().copied().collect::<Vec<_>>()),
                    Some(vec![2]),
                    "first click at {last:?}, page {:?}",
                    app.page()
                );
                let modifier = egui::Modifiers {
                    command: true,
                    mac_cmd: cfg!(target_os = "macos"),
                    ctrl: !cfg!(target_os = "macos"),
                    ..Default::default()
                };
                let mut click = pointer_click(first, egui::PointerButton::Primary);
                for event in &mut click {
                    if let egui::Event::PointerButton { modifiers, .. } = event {
                        *modifiers = modifier;
                    }
                }
                draw(&mut app, click, modifier);
                assert_eq!(
                    app.picked_rows(&source)
                        .unwrap()
                        .iter()
                        .copied()
                        .collect::<Vec<_>>(),
                    [0, 2]
                );
                draw(
                    &mut app,
                    vec![
                        egui::Event::PointerMoved(last),
                        egui::Event::PointerButton {
                            pos: last,
                            button: egui::PointerButton::Primary,
                            pressed: true,
                            modifiers: egui::Modifiers::NONE,
                        },
                    ],
                    egui::Modifiers::NONE,
                );
                draw(
                    &mut app,
                    vec![egui::Event::PointerMoved(last + egui::vec2(15.0, 0.0))],
                    egui::Modifiers::NONE,
                );
                let payload = egui::DragAndDrop::payload::<DragTrack>(&ctx)
                    .expect("drag from a selected row");
                let expected = if sorted {
                    ["spotify:track:source2", "spotify:track:source0"]
                } else {
                    ["spotify:track:source0", "spotify:track:source2"]
                };
                assert_eq!(
                    payload
                        .items
                        .iter()
                        .map(PlayableItem::uri)
                        .collect::<Vec<_>>(),
                    expected
                );
                assert_eq!(payload.from, None);
                let bounds = tree
                    .nodes
                    .iter()
                    .find(|(_, node)| {
                        node.role() == Role::Button && node.label() == Some("Late night focus")
                    })
                    .unwrap()
                    .1
                    .bounds()
                    .unwrap();
                let target = egui::pos2(
                    ((bounds.x0 + bounds.x1) / 2.0) as f32,
                    ((bounds.y0 + bounds.y1) / 2.0) as f32,
                );
                let before = app.playlist_pages["pl1"].items.items.len();
                let playing = app.current_track_uri();
                draw(
                    &mut app,
                    vec![egui::Event::PointerMoved(target)],
                    egui::Modifiers::NONE,
                );
                draw(
                    &mut app,
                    vec![egui::Event::PointerButton {
                        pos: target,
                        button: egui::PointerButton::Primary,
                        pressed: false,
                        modifiers: egui::Modifiers::NONE,
                    }],
                    egui::Modifiers::NONE,
                );
                assert_eq!(
                    app.playlist_pages["pl1"].items.items[before..]
                        .iter()
                        .map(|row| row.playable().unwrap().uri())
                        .collect::<Vec<_>>(),
                    expected
                );
                let sent = app.backend.take_playlist_add_requests();
                assert!(
                    matches!(sent.as_slice(), [crate::backend::ApiRequest::AddToPlaylist { playlist_id, uris, position: None, .. }] if playlist_id == "pl1" && uris == &expected)
                );
                assert_eq!(app.current_track_uri(), playing);
                app.backend.shutdown();
            }
        }
    }

    /// Double-clicking a playable Library row plays its context, in both the
    /// normal and compact sidebar modes. The first click still opens the page.
    #[test]
    fn double_clicking_a_sidebar_row_plays_its_context() {
        for compact in [false, true] {
            let (ctx, mut app) = accessible_app(&format!("sidebar-double-click-{compact}"));
            app.settings.sidebar_compact = compact;
            let view = crate::ui::sidebar::show;
            view_frame(&ctx, &mut app, vec![], view);
            let painted = view_frame(&ctx, &mut app, vec![], view);
            let name = sidebar_text(&painted, "Sunday morning").center();
            app.actions.clear();
            let [first, second] = double_click(name);
            view_frame(&ctx, &mut app, first, view);
            view_frame(&ctx, &mut app, second, view);
            assert_eq!(played_contexts(&app), ["spotify:playlist:pl2"]);
            assert!(
                app.actions.iter().any(
                    |action| matches!(action, Action::OpenFrom { page: Page::Playlist(id), .. } if id == "pl2")
                ),
                "double click must still open the page"
            );
            app.backend.shutdown();
        }
    }

    /// A single Library row click keeps navigating and never starts playback.
    #[test]
    fn single_clicking_a_sidebar_row_only_navigates() {
        let (ctx, mut app) = accessible_app("sidebar-single-click");
        let view = crate::ui::sidebar::show;
        view_frame(&ctx, &mut app, vec![], view);
        let painted = view_frame(&ctx, &mut app, vec![], view);
        let name = sidebar_text(&painted, "Sunday morning").center();
        app.actions.clear();
        view_frame(
            &ctx,
            &mut app,
            pointer_click(name, egui::PointerButton::Primary),
            view,
        );
        assert!(played_contexts(&app).is_empty());
        assert!(
            app.actions
                .iter()
                .any(|action| matches!(action, Action::OpenFrom { page: Page::Playlist(id), .. } if id == "pl2"))
        );
        app.backend.shutdown();
    }

    /// A Liked Songs row plays the collection while its rows are still
    /// loading. It used to play only the loaded rows as a nameless list,
    /// which stopped after the last of them and gave Spotify no context.
    #[test]
    fn a_liked_row_plays_the_collection_before_all_rows_load() {
        use egui::accesskit::{Action as AccessibleAction, Role};
        let (ctx, mut app) = accessible_app("liked-row-plays-collection");
        app.open(Page::LikedSongs);
        let liked = &mut app.library.liked;
        liked.next_offset = Some(liked.items.len() as u32);
        assert!(!app.library.liked.is_complete(), "more rows to load");
        let chosen = PlayableItem::Track(app.library.liked.items[1].track.clone());
        let label = format!("Play {}, {}", chosen.name(), chosen.subtitle());
        // Only the page: its actions stay queued instead of being applied.
        let render = |app: &mut App, events| {
            let mut output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(1280.0, 2200.0),
                    )),
                    events,
                    ..Default::default()
                },
                |ui| crate::ui::collection::liked(app, ui),
            );
            output.textures_delta.clear();
            output
                .platform_output
                .accesskit_update
                .expect("screen-reader tree")
        };
        render(&mut app, vec![]);
        let tree = render(&mut app, vec![]);
        let row = accessible_node(&tree, &label, Role::Button);
        app.actions.clear();
        render(
            &mut app,
            vec![accessible_action(row, AccessibleAction::Click, None)],
        );
        let played = app.actions.iter().find_map(|action| match action {
            Action::PlayFromRow {
                context: RowContext::Context { uri: context, .. },
                uri,
                ..
            } => Some((context.clone(), uri.clone())),
            _ => None,
        });
        assert_eq!(
            played,
            Some((
                "spotify:user:demo:collection".to_string(),
                chosen.uri().to_string()
            ))
        );
        app.backend.shutdown();
    }

    #[test]
    fn double_clicking_a_sidebar_liked_row_plays_the_collection() {
        let (ctx, mut app) = accessible_app("sidebar-double-click-liked");
        let view = crate::ui::sidebar::show;
        view_frame(&ctx, &mut app, vec![], view);
        let painted = view_frame(&ctx, &mut app, vec![], view);
        let name = sidebar_text(&painted, "Liked Songs").center();
        app.actions.clear();
        let [first, second] = double_click(name);
        view_frame(&ctx, &mut app, first, view);
        view_frame(&ctx, &mut app, second, view);
        assert_eq!(played_contexts(&app), ["spotify:user:demo:collection"]);
        app.backend.shutdown();
    }

    #[test]
    fn double_clicking_a_sidebar_folder_plays_nothing() {
        use crate::player::RootlistEntry;
        let (ctx, mut app) = accessible_app("sidebar-double-click-folder");
        app.rootlist = vec![
            RootlistEntry::FolderStart {
                id: "f1".into(),
                name: "Focus".into(),
            },
            RootlistEntry::Playlist("spotify:playlist:pl1".into()),
            RootlistEntry::Playlist("spotify:playlist:pl2".into()),
            RootlistEntry::FolderEnd,
        ];
        let view = crate::ui::sidebar::show;
        view_frame(&ctx, &mut app, vec![], view);
        let painted = view_frame(&ctx, &mut app, vec![], view);
        let name = sidebar_text(&painted, "Focus").center();
        app.actions.clear();
        let [first, second] = double_click(name);
        view_frame(&ctx, &mut app, first, view);
        view_frame(&ctx, &mut app, second, view);
        assert!(played_contexts(&app).is_empty(), "folders must not play");
        app.backend.shutdown();
    }

    /// A folder row opens the folder. Opening it moves other rows under
    /// the pointer, so the second click of a double click lands on a row
    /// the first never touched: that row neither opens nor plays.
    #[test]
    fn double_clicking_a_sidebar_folder_opens_it_and_nothing_under_it() {
        use crate::player::RootlistEntry;
        let (ctx, mut app) = accessible_app("sidebar-double-click-open-folder");
        app.rootlist = vec![
            RootlistEntry::FolderStart {
                id: "f1".into(),
                name: "Focus".into(),
            },
            RootlistEntry::Playlist("spotify:playlist:pl1".into()),
            RootlistEntry::Playlist("spotify:playlist:pl2".into()),
            RootlistEntry::Playlist("spotify:playlist:pl3".into()),
            RootlistEntry::FolderEnd,
        ];
        let view = crate::ui::sidebar::show;
        view_frame(&ctx, &mut app, vec![], view);
        let painted = view_frame(&ctx, &mut app, vec![], view);
        let name = sidebar_text(&painted, "Focus").center();
        app.actions.clear();
        let [first, second] = double_click(name);
        view_frame(&ctx, &mut app, first, view);
        assert!(
            app.actions
                .iter()
                .any(|action| matches!(action, Action::EnterLibraryFolder(Some(id)) if id == "f1")),
            "a folder row opens the folder"
        );
        for action in std::mem::take(&mut app.actions) {
            app.apply(action, &ctx);
        }
        assert_eq!(app.library_folder.as_deref(), Some("f1"));
        // The opened folder is drawn before the second click arrives, as
        // the app repaints after the first.
        view_frame(&ctx, &mut app, vec![], view);
        let opened = view_frame(&ctx, &mut app, second, view);
        assert!(
            opened
                .iter()
                .any(|(text, rect)| text != "Focus" && rect.contains(name)),
            "a row of the opened folder sits under the pointer"
        );
        assert!(played_contexts(&app).is_empty(), "nothing plays");
        assert!(
            !app.actions
                .iter()
                .any(|action| matches!(action, Action::Open(_))),
            "nothing opens"
        );
        app.backend.shutdown();
    }

    /// In the grid, a double click on a folder card opens the folder; the
    /// second click, on whatever card slid under the pointer, plays nothing
    /// and opens nothing, its play button included.
    #[test]
    fn double_clicking_a_grid_folder_card_opens_it_and_nothing_under_it() {
        use crate::player::RootlistEntry;
        let (ctx, mut app) = accessible_app("grid-double-click-open-folder");
        app.settings.sidebar_grid = true;
        app.rootlist = vec![
            RootlistEntry::FolderStart {
                id: "f1".into(),
                name: "Focus".into(),
            },
            RootlistEntry::Playlist("spotify:playlist:pl1".into()),
            RootlistEntry::Playlist("spotify:playlist:pl2".into()),
            RootlistEntry::Playlist("spotify:playlist:pl3".into()),
            RootlistEntry::FolderEnd,
        ];
        // Under the top bar, where the whole window draws it too.
        let view = |app: &mut App, ui: &mut egui::Ui| {
            crate::ui::topbar::panel(app, ui);
            crate::ui::sidebar::show(app, ui);
        };
        view_frame(&ctx, &mut app, vec![], view);
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        let folder = tree
            .nodes
            .iter()
            .find(|(_, node)| node.label() == Some("Focus, folder, collapsed"))
            .and_then(|(_, node)| node.bounds())
            .expect("the folder card");
        // Open it once to learn which card's play button lands on the
        // folder card.
        app.library_folder = Some("f1".into());
        view_frame(&ctx, &mut app, vec![], view);
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        let spot = tree
            .nodes
            .iter()
            .filter(|(_, node)| {
                node.role() == egui::accesskit::Role::Button
                    && node.label().is_some_and(|label| label.starts_with("Play "))
            })
            .filter_map(|(_, node)| node.bounds())
            .map(|play| {
                egui::pos2(
                    ((play.x0 + play.x1) / 2.0) as f32,
                    ((play.y0 + play.y1) / 2.0) as f32,
                )
            })
            .find(|spot| {
                folder.x0 <= spot.x as f64
                    && spot.x as f64 <= folder.x1
                    && folder.y0 <= spot.y as f64
                    && spot.y as f64 <= folder.y1
            })
            .expect("a play button of the opened folder sits over the folder card");
        app.library_folder = None;
        for _ in 0..40 {
            view_frame(&ctx, &mut app, vec![], view);
        }
        app.actions.clear();
        let [first, second] = double_click(spot);
        view_frame(&ctx, &mut app, first, view);
        assert!(
            app.actions
                .iter()
                .any(|action| matches!(action, Action::EnterLibraryFolder(Some(id)) if id == "f1")),
            "a folder card opens the folder"
        );
        for action in std::mem::take(&mut app.actions) {
            app.apply(action, &ctx);
        }
        view_frame(&ctx, &mut app, vec![], view);
        view_frame(&ctx, &mut app, second, view);
        assert!(played_contexts(&app).is_empty(), "nothing plays");
        assert!(
            !app.actions
                .iter()
                .any(|action| matches!(action, Action::Open(_) | Action::TogglePlay)),
            "nothing opens or toggles"
        );
        app.backend.shutdown();
    }

    /// The arrow beside a folder rolls it up in place; the rest of the row
    /// opens the folder.
    #[test]
    fn a_sidebar_folder_arrow_rolls_it_up_and_its_row_opens_it() {
        use crate::player::RootlistEntry;
        let (ctx, mut app) = accessible_app("sidebar-folder-arrow");
        app.rootlist = vec![
            RootlistEntry::FolderStart {
                id: "f1".into(),
                name: "Focus".into(),
            },
            RootlistEntry::Playlist("spotify:playlist:pl1".into()),
            RootlistEntry::Playlist("spotify:playlist:pl2".into()),
            RootlistEntry::FolderEnd,
        ];
        let view = crate::ui::sidebar::show;
        view_frame(&ctx, &mut app, vec![], view);
        let painted = view_frame(&ctx, &mut app, vec![], view);
        let name = sidebar_text(&painted, "Focus");
        let subtitle = sidebar_text(&painted, "Folder \u{2022} 2 playlists");
        let arrow = egui::pos2(
            name.left() - 38.0,
            (name.center().y + subtitle.center().y) / 2.0,
        );
        app.actions.clear();
        view_frame(
            &ctx,
            &mut app,
            pointer_click(arrow, egui::PointerButton::Primary),
            view,
        );
        assert!(
            app.actions
                .iter()
                .any(|action| matches!(action, Action::ToggleLibraryFolder(id) if id == "f1")),
            "the arrow rolls the folder up"
        );
        assert!(
            !app.actions
                .iter()
                .any(|action| matches!(action, Action::EnterLibraryFolder(_))),
            "the arrow does not open the folder"
        );

        // Well past a double click, the row itself opens the folder.
        app.actions.clear();
        for _ in 0..40 {
            view_frame(&ctx, &mut app, vec![], view);
        }
        view_frame(
            &ctx,
            &mut app,
            pointer_click(name.center(), egui::PointerButton::Primary),
            view,
        );
        assert!(
            app.actions
                .iter()
                .any(|action| matches!(action, Action::EnterLibraryFolder(Some(id)) if id == "f1")),
            "the row opens the folder"
        );
        assert!(
            !app.actions
                .iter()
                .any(|action| matches!(action, Action::ToggleLibraryFolder(_))),
            "the row does not roll the folder up"
        );
        app.backend.shutdown();
    }

    /// The cover play button sits on top of its row. A double click on it
    /// sends one play command, not one for each click plus the row's.
    #[test]
    fn double_clicking_a_sidebar_cover_plays_once() {
        let (ctx, mut app) = accessible_app("sidebar-double-click-cover");
        let view = crate::ui::sidebar::show;
        view_frame(&ctx, &mut app, vec![], view);
        let painted = view_frame(&ctx, &mut app, vec![], view);
        let name = sidebar_text(&painted, "Sunday morning");
        // The cover is the 44 point square centered 34 points left of the
        // name and on the row's centre, nine points below the name line.
        let cover = egui::pos2(name.left() - 34.0, name.center().y + 9.0);
        app.actions.clear();
        let [first, second] = double_click(cover);
        view_frame(&ctx, &mut app, first, view);
        assert_eq!(played_contexts(&app), ["spotify:playlist:pl2"]);
        view_frame(&ctx, &mut app, second, view);
        assert_eq!(
            played_contexts(&app),
            ["spotify:playlist:pl2"],
            "the second click must not play again"
        );
        app.backend.shutdown();
    }

    /// The cover's control follows its row: the playlist that is playing
    /// offers pause on its cover, not a restart of the context.
    #[test]
    fn clicking_the_cover_of_the_playing_playlist_pauses() {
        let (ctx, mut app) = accessible_app("sidebar-cover-pause");
        let view = crate::ui::sidebar::show;
        view_frame(&ctx, &mut app, vec![], view);
        let painted = view_frame(&ctx, &mut app, vec![], view);
        // The demo's remote snapshot plays the "Late night focus" playlist.
        let name = sidebar_text(&painted, "Late night focus");
        let cover = egui::pos2(name.left() - 34.0, name.center().y + 9.0);
        app.actions.clear();
        let [click, _] = double_click(cover);
        view_frame(&ctx, &mut app, click, view);
        assert!(
            app.actions
                .iter()
                .any(|action| matches!(action, Action::TogglePlay)),
            "the playing playlist's cover pauses"
        );
        assert!(
            played_contexts(&app).is_empty(),
            "the playing playlist must not be started over"
        );
        app.backend.shutdown();
    }

    /// A paused context keeps the play glyph, and pressing it resumes where
    /// the song was instead of starting the context over.
    #[test]
    fn clicking_the_cover_of_the_paused_playlist_resumes() {
        let (ctx, mut app) = accessible_app("sidebar-cover-resume");
        // The demo's remote snapshot plays "Late night focus"; pause it.
        app.remote.as_mut().unwrap().state.is_playing = false;
        let view = crate::ui::sidebar::show;
        view_frame(&ctx, &mut app, vec![], view);
        let painted = view_frame(&ctx, &mut app, vec![], view);
        let name = sidebar_text(&painted, "Late night focus");
        let cover = egui::pos2(name.left() - 34.0, name.center().y + 9.0);
        app.actions.clear();
        let [click, _] = double_click(cover);
        view_frame(&ctx, &mut app, click, view);
        assert!(
            app.actions
                .iter()
                .any(|action| matches!(action, Action::TogglePlay)),
            "the paused playlist's cover resumes"
        );
        assert!(
            played_contexts(&app).is_empty(),
            "the paused playlist must not be started over"
        );
        app.backend.shutdown();
    }

    /// The cover and title in the bottom-left player are a song source, not
    /// just links. The sidebar can therefore receive the same complete row it
    /// receives when a table song is dragged.
    #[test]
    fn dragging_the_now_playing_song_supplies_a_playlist_row() {
        let root = std::env::temp_dir().join(format!(
            "spotifast-now-playing-drag-test-{}",
            std::process::id()
        ));
        let dirs = AppDirs {
            config: root.join("config"),
            state: root.join("state"),
            cache: root.join("cache"),
        };
        let ctx = egui::Context::default();
        let waker = crate::backend::Waker::default();
        waker.attach(&ctx);
        let mut app = App::new(
            &waker,
            dirs,
            Settings::default(),
            AppOptions {
                media_controls: false,
                restore_sign_in: false,
                tray: false,
                autostart: false,
            },
        );
        app.attach(&ctx);
        populate(&mut app);
        for _ in 0..3 {
            frame(&ctx, &mut app);
        }

        let start = egui::pos2(NOW_PLAYING_COVER_X, 744.0);
        frame_events(
            &ctx,
            &mut app,
            vec![
                egui::Event::PointerMoved(start),
                egui::Event::PointerButton {
                    pos: start,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
        frame_events(
            &ctx,
            &mut app,
            vec![egui::Event::PointerMoved(start + egui::vec2(20.0, -10.0))],
        );

        let payload = egui::DragAndDrop::payload::<DragTrack>(&ctx)
            .expect("dragging the bottom-left song should create a song payload");
        assert_eq!(payload.items.len(), 1);
        assert_eq!(payload.items[0].uri(), "spotify:track:trk0");
        assert_eq!(payload.from, None, "this is an add, not a playlist move");

        egui::DragAndDrop::clear_payload(&ctx);
        frame_events(
            &ctx,
            &mut app,
            vec![egui::Event::PointerButton {
                pos: start,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: egui::Modifiers::NONE,
            }],
        );
        app.backend.shutdown();
        let _ = std::fs::remove_dir_all(root);
    }

    /// Dropping a dragged song on the queue button in the player bar queues
    /// it, the same as the "Add to queue" menu item.
    #[test]
    fn dropping_a_dragged_song_on_the_queue_button_queues_it() {
        let (ctx, mut app) = accessible_app("queue-button-drop");
        let source_uri = app
            .queue
            .get()
            .unwrap()
            .currently_playing
            .clone()
            .unwrap()
            .uri()
            .to_string();

        accessible_frame(&ctx, &mut app, vec![]);
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        let button = accessible_node(&tree, "Queue", egui::accesskit::Role::CheckBox);
        let bounds = tree
            .nodes
            .iter()
            .find(|(id, _)| *id == button)
            .unwrap()
            .1
            .bounds()
            .unwrap();
        let end = egui::pos2(
            (bounds.x0 + bounds.x1) as f32 / 2.0,
            (bounds.y0 + bounds.y1) as f32 / 2.0,
        );

        // Drag the now-playing song from the bottom-left player, same
        // starting point as the equivalent playlist-insert test.
        let start = egui::pos2(NOW_PLAYING_COVER_X, 744.0);
        frame_events(
            &ctx,
            &mut app,
            vec![
                egui::Event::PointerMoved(start),
                egui::Event::PointerButton {
                    pos: start,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
        frame_events(
            &ctx,
            &mut app,
            vec![egui::Event::PointerMoved(start + egui::vec2(20.0, -10.0))],
        );
        let payload = egui::DragAndDrop::payload::<DragTrack>(&ctx)
            .expect("dragging the now-playing song should create a payload");
        assert_eq!(payload.items[0].uri(), source_uri);

        frame_events(&ctx, &mut app, vec![egui::Event::PointerMoved(end)]);
        frame_events(
            &ctx,
            &mut app,
            vec![egui::Event::PointerButton {
                pos: end,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: egui::Modifiers::NONE,
            }],
        );

        assert_eq!(app.manual_queue, vec![source_uri]);
        assert!(
            app.toasts
                .iter()
                .any(|toast| toast.message == "1 song added to queue"),
            "{:?}",
            app.toasts
        );
        app.backend.shutdown();
    }

    /// Dropping a dragged song anywhere on the open queue list (side panel
    /// or full page) queues it. The queue has no positional drop slots, so
    /// any point in the list works, not just the toggle button.
    #[test]
    fn dropping_a_dragged_song_on_the_open_queue_list_queues_it() {
        let (ctx, mut app) = accessible_app("queue-list-drop");
        app.show_queue_panel = true;
        let source_uri = app
            .queue
            .get()
            .unwrap()
            .currently_playing
            .clone()
            .unwrap()
            .uri()
            .to_string();
        for _ in 0..3 {
            frame_events(&ctx, &mut app, vec![]);
        }

        // A point well inside the queue side panel's body, clear of its
        // close/save buttons and tab chips.
        let end = egui::pos2(1100.0, 300.0);

        let start = egui::pos2(NOW_PLAYING_COVER_X, 744.0);
        frame_events(
            &ctx,
            &mut app,
            vec![
                egui::Event::PointerMoved(start),
                egui::Event::PointerButton {
                    pos: start,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
        frame_events(
            &ctx,
            &mut app,
            vec![egui::Event::PointerMoved(start + egui::vec2(20.0, -10.0))],
        );
        let payload = egui::DragAndDrop::payload::<DragTrack>(&ctx)
            .expect("dragging the now-playing song should create a payload");
        assert_eq!(payload.items[0].uri(), source_uri);

        frame_events(&ctx, &mut app, vec![egui::Event::PointerMoved(end)]);
        frame_events(
            &ctx,
            &mut app,
            vec![egui::Event::PointerButton {
                pos: end,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: egui::Modifiers::NONE,
            }],
        );

        assert_eq!(app.manual_queue, vec![source_uri]);
        assert!(
            app.toasts
                .iter()
                .any(|toast| toast.message == "1 song added to queue"),
            "{:?}",
            app.toasts
        );
        app.backend.shutdown();
    }

    /// Seeds three manually queued songs at the front of "Playing next",
    /// named "Queued 0".."Queued 2", for the queue-reorder tests below.
    /// Also makes the local player the active target, the only case where
    /// the queue can be reordered or inserted into positionally.
    fn seed_queued_songs(app: &mut App) -> Vec<String> {
        app.local_ready = true;
        app.local.track = Some(crate::player::LocalTrack {
            uri: app.now_playing().unwrap().uri,
            ..Default::default()
        });
        app.local.playback = crate::player::Playback::Paused;
        let songs: Vec<Track> = (0..3)
            .map(|index| {
                let mut t = track(index);
                t.uri = format!("spotify:track:queued{index}");
                t.id = Some(format!("queued{index}"));
                t.name = format!("Queued {index}");
                t
            })
            .collect();
        if let Loadable::Loaded(queue) = &mut app.queue {
            for (offset, song) in songs.iter().enumerate() {
                queue
                    .queue
                    .insert(offset, PlayableItem::Track(song.clone()));
            }
        }
        let uris: Vec<String> = songs.iter().map(|song| song.uri.clone()).collect();
        app.manual_queue = uris.clone();
        uris
    }

    /// Dragging a song already in "Playing next" and dropping it elsewhere
    /// in the queue moves it there instead of adding a duplicate.
    #[test]
    fn dragging_a_queued_row_within_the_queue_reorders_it() {
        let (ctx, mut app) = accessible_app("queue-reorder");
        app.show_queue_panel = true;
        // The next song on top, under the playing one, as this was written for.
        app.settings.queue_flipped = true;
        let uris = seed_queued_songs(&mut app);
        for _ in 0..3 {
            frame_events(&ctx, &mut app, vec![]);
        }
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        let row_rect = |name: &str| {
            let prefix = format!("Play {name},");
            let bounds = tree
                .nodes
                .iter()
                .find(|(_, node)| {
                    node.role() == egui::accesskit::Role::Button
                        && node.label().is_some_and(|text| text.starts_with(&prefix))
                })
                .unwrap_or_else(|| panic!("missing row {name}"))
                .1
                .bounds()
                .unwrap();
            egui::Rect::from_min_max(
                egui::pos2(bounds.x0 as f32, bounds.y0 as f32),
                egui::pos2(bounds.x1 as f32, bounds.y1 as f32),
            )
        };
        let start_row = row_rect("Queued 0");
        let start = egui::pos2(start_row.left() + 80.0, start_row.center().y);
        // Dropped past the last queued row: moves to the end of "Playing next".
        let last_row = row_rect("Queued 2");
        let end = egui::pos2(last_row.left() + 130.0, last_row.bottom() - 1.0);

        frame_events(
            &ctx,
            &mut app,
            vec![
                egui::Event::PointerMoved(start),
                egui::Event::PointerButton {
                    pos: start,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
        frame_events(
            &ctx,
            &mut app,
            vec![egui::Event::PointerMoved(start + egui::vec2(15.0, -10.0))],
        );
        let payload =
            egui::DragAndDrop::payload::<DragTrack>(&ctx).expect("a reorderable queue row drags");
        assert_eq!(
            payload.from,
            Some(("queue".to_string(), 0)),
            "the queue row must tag itself as the move source"
        );

        frame_events(&ctx, &mut app, vec![egui::Event::PointerMoved(end)]);
        frame_events(
            &ctx,
            &mut app,
            vec![egui::Event::PointerButton {
                pos: end,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: egui::Modifiers::NONE,
            }],
        );

        assert_eq!(
            app.manual_queue,
            vec![uris[1].clone(), uris[2].clone(), uris[0].clone()],
            "moved, not duplicated"
        );
        app.backend.shutdown();
    }

    /// Right-clicking a song under Playing next offers to take it out of
    /// the queue, and doing so removes that row; a Next up row, which
    /// plays from the context, offers no such entry (#721).
    #[test]
    fn a_queued_rows_menu_removes_it_from_the_queue() {
        use egui::accesskit::Role;
        let (ctx, mut app) = accessible_app("queue-remove");
        app.show_queue_panel = true;
        let uris = seed_queued_songs(&mut app);
        for _ in 0..3 {
            frame_events(&ctx, &mut app, vec![]);
        }
        // The queue panel's own row: some of its songs are also on the
        // page behind it, and the panel opens against the right edge.
        let row_center = |tree: &egui::accesskit::TreeUpdate, name: &str| {
            let prefix = format!("Play {name},");
            let bounds = tree
                .nodes
                .iter()
                .find(|(_, node)| {
                    node.role() == Role::Button
                        && node.label().is_some_and(|text| text.starts_with(&prefix))
                        && node
                            .bounds()
                            .is_some_and(|bounds| bounds.x0 >= 900.0 && bounds.y1 <= 800.0)
                })
                .unwrap_or_else(|| panic!("missing queue row {name}"))
                .1
                .bounds()
                .unwrap();
            egui::pos2(
                ((bounds.x0 + bounds.x1) / 2.0) as f32,
                ((bounds.y0 + bounds.y1) / 2.0) as f32,
            )
        };
        let has_remove = |tree: &egui::accesskit::TreeUpdate| {
            tree.nodes
                .iter()
                .any(|(_, node)| node.label() == Some("Remove from queue"))
        };

        let tree = accessible_frame(&ctx, &mut app, vec![]);
        let next_up = row_center(&tree, "Otomo");
        accessible_frame(
            &ctx,
            &mut app,
            pointer_click(next_up, egui::PointerButton::Secondary),
        );
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        accessible_node(&tree, "Add to queue", Role::Button);
        assert!(!has_remove(&tree), "a Next up row cannot be removed");
        accessible_frame(
            &ctx,
            &mut app,
            vec![keyboard(egui::Key::Escape, egui::Modifiers::NONE)],
        );

        let tree = accessible_frame(&ctx, &mut app, vec![]);
        let queued = row_center(&tree, "Queued 1");
        accessible_frame(
            &ctx,
            &mut app,
            pointer_click(queued, egui::PointerButton::Secondary),
        );
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        let remove = accessible_node(&tree, "Remove from queue", Role::Button);
        accessible_frame(
            &ctx,
            &mut app,
            vec![accessible_action(
                remove,
                egui::accesskit::Action::Click,
                None,
            )],
        );
        assert_eq!(app.manual_queue, [uris[0].clone(), uris[2].clone()]);
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        assert!(
            !tree.nodes.iter().any(|(_, node)| node
                .label()
                .is_some_and(|text| text.starts_with("Play Queued 1,"))),
            "the removed row leaves the queue at once"
        );
        app.backend.shutdown();
    }

    /// If the playing song advances (consuming the front queued row) while a
    /// queued row is mid-drag, the drop must still act on the song that was
    /// actually picked up, not on whatever now sits at the drag's recorded
    /// start index.
    #[test]
    fn dragging_a_queued_row_while_next_advances_moves_the_dragged_song() {
        let (ctx, mut app) = accessible_app("queue-reorder-mid-drag-advance");
        app.show_queue_panel = true;
        let uris = seed_queued_songs(&mut app);
        for _ in 0..3 {
            frame_events(&ctx, &mut app, vec![]);
        }
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        let row_rect = |name: &str| {
            let prefix = format!("Play {name},");
            let bounds = tree
                .nodes
                .iter()
                .find(|(_, node)| {
                    node.role() == egui::accesskit::Role::Button
                        && node.label().is_some_and(|text| text.starts_with(&prefix))
                })
                .unwrap_or_else(|| panic!("missing row {name}"))
                .1
                .bounds()
                .unwrap();
            egui::Rect::from_min_max(
                egui::pos2(bounds.x0 as f32, bounds.y0 as f32),
                egui::pos2(bounds.x1 as f32, bounds.y1 as f32),
            )
        };
        // "Queued 1" is dragged; row 0's slot is the drop target, captured
        // now so the drop still lands there once row 0 shifts up.
        let start_row = row_rect("Queued 1");
        let start = egui::pos2(start_row.left() + 80.0, start_row.center().y);
        let front_slot = row_rect("Queued 0");
        let end = egui::pos2(front_slot.left() + 130.0, front_slot.top() + 1.0);

        frame_events(
            &ctx,
            &mut app,
            vec![
                egui::Event::PointerMoved(start),
                egui::Event::PointerButton {
                    pos: start,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
        frame_events(
            &ctx,
            &mut app,
            vec![egui::Event::PointerMoved(start + egui::vec2(15.0, -10.0))],
        );
        let payload =
            egui::DragAndDrop::payload::<DragTrack>(&ctx).expect("a reorderable queue row drags");
        assert_eq!(
            payload.from,
            Some(("queue".to_string(), 1)),
            "the queue row must tag itself as the move source"
        );

        // "Next" fires mid-drag: the front queued row is consumed and every
        // later row's index shifts down by one, so index 1 (the recorded
        // drag source) now names "Queued 2" instead of the dragged song.
        app.manual_queue.remove(0);
        if let Loadable::Loaded(queue) = &mut app.queue {
            queue.queue.remove(0);
        }

        frame_events(&ctx, &mut app, vec![egui::Event::PointerMoved(end)]);
        frame_events(
            &ctx,
            &mut app,
            vec![egui::Event::PointerButton {
                pos: end,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: egui::Modifiers::NONE,
            }],
        );

        // The dragged song ("Queued 1") had already shifted to the front on
        // its own; dropping it back on the front slot is a no-op. Trusting
        // the stale index 1 would instead have moved "Queued 2" (the wrong
        // song) to the front.
        assert_eq!(
            app.manual_queue,
            vec![uris[1].clone(), uris[2].clone()],
            "the dragged song stays put instead of the wrong row moving"
        );
        app.backend.shutdown();
    }

    /// "Next up" plays from the current context, not from a list Spotifast
    /// can rewrite, so it is never a drop target: dropping a queued row on
    /// it must not move or insert anything, even though the row sits inside
    /// the same scrollable list as "Playing next".
    #[test]
    fn dropping_a_queued_row_on_next_up_does_nothing() {
        let (ctx, mut app) = accessible_app("queue-reorder-next-up-not-a-target");
        app.show_queue_panel = true;
        let uris = seed_queued_songs(&mut app);
        for _ in 0..3 {
            frame_events(&ctx, &mut app, vec![]);
        }
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        // "Otomo" is also a demo library track shown elsewhere on the page
        // behind the queue side panel, so match on the queue panel's own
        // on-screen column (it opens flush against the right edge) rather
        // than the first node with a matching label.
        let row_rect = |name: &str| {
            let prefix = format!("Play {name},");
            let bounds = tree
                .nodes
                .iter()
                .find(|(_, node)| {
                    node.role() == egui::accesskit::Role::Button
                        && node.label().is_some_and(|text| text.starts_with(&prefix))
                        && node
                            .bounds()
                            .is_some_and(|bounds| bounds.x0 >= 900.0 && bounds.y1 <= 800.0)
                })
                .unwrap_or_else(|| panic!("missing on-screen queue row {name}"))
                .1
                .bounds()
                .unwrap();
            egui::Rect::from_min_max(
                egui::pos2(bounds.x0 as f32, bounds.y0 as f32),
                egui::pos2(bounds.x1 as f32, bounds.y1 as f32),
            )
        };
        let start_row = row_rect("Queued 0");
        let start = egui::pos2(start_row.left() + 80.0, start_row.center().y);
        // "Otomo" is the first row of "Next up", from the default demo
        // queue past the three manually queued rows seeded above.
        let next_up_row = row_rect("Otomo");
        // The "Next up" heading sits just below Playing next's last row.
        let heading = tree
            .nodes
            .iter()
            .find(|(_, node)| node.label() == Some("Next up") || node.value() == Some("Next up"))
            .and_then(|(_, node)| node.bounds())
            .expect("the Next up heading");
        let heading = egui::Rect::from_min_max(
            egui::pos2(heading.x0 as f32, heading.y0 as f32),
            egui::pos2(heading.x1 as f32, heading.y1 as f32),
        );

        for end in [
            egui::pos2(next_up_row.left() + 130.0, next_up_row.center().y),
            egui::pos2(heading.left() + 130.0, heading.center().y),
            egui::pos2(heading.left() + 130.0, heading.top() + 1.0),
        ] {
            frame_events(
                &ctx,
                &mut app,
                vec![
                    egui::Event::PointerMoved(start),
                    egui::Event::PointerButton {
                        pos: start,
                        button: egui::PointerButton::Primary,
                        pressed: true,
                        modifiers: egui::Modifiers::NONE,
                    },
                ],
            );
            frame_events(
                &ctx,
                &mut app,
                vec![egui::Event::PointerMoved(start + egui::vec2(15.0, -10.0))],
            );
            egui::DragAndDrop::payload::<DragTrack>(&ctx).expect("a reorderable queue row drags");

            frame_events(&ctx, &mut app, vec![egui::Event::PointerMoved(end)]);
            frame_events(
                &ctx,
                &mut app,
                vec![egui::Event::PointerButton {
                    pos: end,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: egui::Modifiers::NONE,
                }],
            );
            frame_events(&ctx, &mut app, vec![]);

            assert_eq!(
                app.manual_queue, uris,
                "Next up is never a drop target: nothing moves or gets inserted (dropped at {end:?})"
            );
        }
        app.backend.shutdown();
    }

    /// Holding a dragged queue row at the bottom edge of the open queue
    /// scrolls it, as the playlist table does, so a row can be moved past
    /// the rows that fit on screen.
    #[test]
    fn dragging_a_queued_row_scrolls_a_long_playing_next() {
        use egui::accesskit::Role;
        let (ctx, mut app) = accessible_app("queue-drag-scroll");
        app.show_queue_panel = true;
        // The next song on top, under the playing one, as this was written for.
        app.settings.queue_flipped = true;
        seed_queued_songs(&mut app);
        let songs: Vec<Track> = (3..40)
            .map(|index| {
                let mut t = track(index);
                t.uri = format!("spotify:track:queued{index}");
                t.id = Some(format!("queued{index}"));
                t.name = format!("Queued {index}");
                t
            })
            .collect();
        if let Loadable::Loaded(queue) = &mut app.queue {
            for (offset, song) in songs.iter().enumerate() {
                queue
                    .queue
                    .insert(3 + offset, PlayableItem::Track(song.clone()));
            }
        }
        app.manual_queue
            .extend(songs.iter().map(|song| song.uri.clone()));
        let uris = app.manual_queue.clone();
        let on_screen = |tree: &egui::accesskit::TreeUpdate, name: &str| {
            let prefix = format!("Play {name},");
            tree.nodes.iter().find_map(|(_, node)| {
                (node.role() == Role::Button
                    && node.label().is_some_and(|text| text.starts_with(&prefix)))
                .then(|| node.bounds())
                .flatten()
                .filter(|bounds| bounds.x0 >= 900.0)
            })
        };
        for _ in 0..3 {
            frame_events(&ctx, &mut app, vec![]);
        }
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        assert!(
            on_screen(&tree, "Queued 39").is_none(),
            "the last queued row starts out of view"
        );
        let first = on_screen(&tree, "Queued 0").expect("the first queued row is shown");
        let start = egui::pos2(first.x0 as f32 + 80.0, ((first.y0 + first.y1) / 2.0) as f32);
        frame_events(
            &ctx,
            &mut app,
            vec![
                egui::Event::PointerMoved(start),
                egui::Event::PointerButton {
                    pos: start,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
        frame_events(
            &ctx,
            &mut app,
            vec![egui::Event::PointerMoved(start + egui::vec2(15.0, -10.0))],
        );
        egui::DragAndDrop::payload::<DragTrack>(&ctx).expect("a reorderable queue row drags");
        frame_events(
            &ctx,
            &mut app,
            vec![egui::Event::PointerMoved(egui::pos2(
                start.x,
                800.0 - crate::settings::PLAYER_BAR_HEIGHTS.0 - 14.0,
            ))],
        );
        for _ in 0..400 {
            frame_events(&ctx, &mut app, vec![]);
        }
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        assert!(
            on_screen(&tree, "Queued 39").is_some(),
            "holding the drag at the bottom edge scrolls Playing next into view"
        );
        assert_eq!(
            app.manual_queue, uris,
            "scrolling alone must not reorder rows"
        );
        egui::DragAndDrop::clear_payload(&ctx);
        app.backend.shutdown();
    }

    /// With nothing manually queued yet, every row the open queue shows
    /// belongs to "Next up", so the panel offers no drop target at all:
    /// neither a Next up row nor its heading takes a dragged song. The
    /// player bar's Queue button still does.
    #[test]
    fn dropping_a_song_on_next_up_with_an_empty_playing_next_does_nothing() {
        use egui::accesskit::Role;
        let (ctx, mut app) = accessible_app("queue-empty-playing-next-not-a-target");
        app.show_queue_panel = true;
        // Make the local player the active target, like `seed_queued_songs`,
        // but leave "Playing next" empty.
        app.local_ready = true;
        app.local.track = Some(crate::player::LocalTrack {
            uri: app.now_playing().unwrap().uri,
            ..Default::default()
        });
        app.local.playback = crate::player::Playback::Paused;
        assert!(app.manual_queue.is_empty());
        assert!(app.queue_locally_reorderable());

        let source_uri = app
            .queue
            .get()
            .unwrap()
            .currently_playing
            .clone()
            .unwrap()
            .uri()
            .to_string();

        for _ in 0..3 {
            frame_events(&ctx, &mut app, vec![]);
        }
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        let bounds_of = |id: egui::accesskit::NodeId| {
            let bounds = tree
                .nodes
                .iter()
                .find(|(node, _)| *node == id)
                .unwrap()
                .1
                .bounds()
                .unwrap();
            egui::Rect::from_min_max(
                egui::pos2(bounds.x0 as f32, bounds.y0 as f32),
                egui::pos2(bounds.x1 as f32, bounds.y1 as f32),
            )
        };
        // "Otomo" is the first row of the default demo queue's "Next up".
        // It is also a demo library track shown elsewhere on the page
        // behind the queue side panel, so match on the queue panel's own
        // on-screen column (it opens flush against the right edge) rather
        // than the first node with a matching label.
        let row = tree
            .nodes
            .iter()
            .find(|(_, node)| {
                node.role() == Role::Button
                    && node
                        .label()
                        .is_some_and(|text| text.starts_with("Play Otomo,"))
                    && node
                        .bounds()
                        .is_some_and(|bounds| bounds.x0 >= 900.0 && bounds.y1 <= 800.0)
            })
            .unwrap_or_else(|| panic!("missing on-screen queue row Otomo"))
            .0;
        let row = bounds_of(row);
        let heading = tree
            .nodes
            .iter()
            .find(|(_, node)| node.label() == Some("Next up") || node.value() == Some("Next up"))
            .expect("the Next up heading")
            .0;
        let heading = bounds_of(heading);
        // The title bar's Queue tile, not the queue panel's Queue tab.
        let button = tree
            .nodes
            .iter()
            .find(|(_, node)| {
                node.role() == Role::CheckBox
                    && node.label() == Some("Queue")
                    && node.bounds().is_some_and(|bounds| bounds.y1 <= 80.0)
            })
            .expect("the title bar's Queue tile")
            .0;
        let button = bounds_of(button);

        let drag_to = |app: &mut App, end: egui::Pos2| {
            let start = egui::pos2(NOW_PLAYING_COVER_X, 744.0);
            frame_events(
                &ctx,
                app,
                vec![
                    egui::Event::PointerMoved(start),
                    egui::Event::PointerButton {
                        pos: start,
                        button: egui::PointerButton::Primary,
                        pressed: true,
                        modifiers: egui::Modifiers::NONE,
                    },
                ],
            );
            frame_events(
                &ctx,
                app,
                vec![egui::Event::PointerMoved(start + egui::vec2(20.0, -10.0))],
            );
            let payload = egui::DragAndDrop::payload::<DragTrack>(&ctx)
                .expect("dragging the now-playing song should create a payload");
            assert_eq!(payload.items[0].uri(), source_uri);
            frame_events(&ctx, app, vec![egui::Event::PointerMoved(end)]);
            frame_events(
                &ctx,
                app,
                vec![egui::Event::PointerButton {
                    pos: end,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: egui::Modifiers::NONE,
                }],
            );
            frame_events(&ctx, app, vec![]);
        };

        for end in [
            egui::pos2(row.left() + 130.0, row.center().y),
            egui::pos2(row.left() + 130.0, row.top() + 2.0),
            heading.center(),
            egui::pos2(heading.left() + 130.0, heading.top() - 2.0),
        ] {
            drag_to(&mut app, end);
            assert!(
                app.manual_queue.is_empty(),
                "Next up is never a drop target, even when Playing next has no rows of its own (dropped at {end:?})"
            );
        }

        drag_to(&mut app, button.center());
        assert_eq!(
            app.manual_queue,
            vec![source_uri],
            "the Queue button still queues the dropped song"
        );
        app.backend.shutdown();
    }

    /// The queue panel runs the way play does: in Queue the next song sits
    /// just above the playing one, in Recent the newest play just below
    /// it, and Both holds the queue above it and what played below; the
    /// setting turns all three the other way up.
    #[test]
    fn the_queue_panel_runs_the_way_play_does() {
        use crate::model::QueueTab;
        let (ctx, mut app) = accessible_app("queue-flow");
        app.show_queue_panel = true;
        seed_queued_songs(&mut app);
        app.recents_view = crate::history::merged(&[], &app.recents.items).into();
        assert!(app.recents_view.len() > 1, "the demo has recent plays");
        let newest = app.recents_view[0].track.name.clone();
        let older = app.recents_view[1].track.name.clone();
        let playing = app
            .queue
            .get()
            .and_then(|queue| queue.currently_playing.clone())
            .unwrap()
            .name()
            .to_string();
        assert!(playing != newest && playing != older);
        for flipped in [false, true] {
            for tab in [QueueTab::Queue, QueueTab::Recents, QueueTab::Both] {
                app.queue_tab = tab;
                app.settings.queue_flipped = flipped;
                for _ in 0..4 {
                    frame_events(&ctx, &mut app, vec![]);
                }
                let tree = accessible_frame(&ctx, &mut app, vec![]);
                // Only the panel's own rows, on the right of the window.
                let left = ctx.content_rect().right() - app.settings.queue_width - 40.0;
                let y = |role: egui::accesskit::Role, prefix: &str| {
                    tree.nodes
                        .iter()
                        .filter(|(_, node)| node.role() == role)
                        .filter(|(_, node)| node.label().is_some_and(|text| text.starts_with(prefix)))
                        .filter_map(|(_, node)| node.bounds())
                        .find(|bounds| bounds.x0 as f32 >= left)
                        .map(|bounds| bounds.y0 as f32)
                        .unwrap_or_else(|| panic!("{tab:?} flipped {flipped}: no {prefix}"))
                };
                let row = |name: &str| y(egui::accesskit::Role::Button, &format!("Play {name},"));
                let now = row(&playing);
                let order: Vec<f32> = match (tab, flipped) {
                    (QueueTab::Queue, false) => vec![row("Queued 2"), row("Queued 0"), now],
                    (QueueTab::Queue, true) => vec![now, row("Queued 0"), row("Queued 2")],
                    (QueueTab::Recents, false) => vec![now, row(&newest), row(&older)],
                    (QueueTab::Recents, true) => vec![row(&older), row(&newest), now],
                    (QueueTab::Both, false) => vec![row("Queued 0"), now, row(&newest)],
                    (QueueTab::Both, true) => vec![row(&newest), now, row("Queued 0")],
                };
                assert!(
                    order.windows(2).all(|pair| pair[0] < pair[1]),
                    "{tab:?} flipped {flipped}: {order:?}"
                );
                // Both opens with the playing song in the middle.
                if tab == QueueTab::Both {
                    assert!((now - 400.0).abs() < 120.0, "flipped {flipped}: {now}");
                }
            }
        }
        app.backend.shutdown();
    }

    /// Dropping a song from elsewhere at a specific row in "Playing next"
    /// inserts it there instead of always appending at the end.
    #[test]
    fn dropping_a_new_song_at_a_queue_position_inserts_it_there() {
        for flipped in [true, false] {
        let (ctx, mut app) = accessible_app(&format!("queue-insert-position-{flipped}"));
        app.show_queue_panel = true;
        app.settings.queue_flipped = flipped;
        let uris = seed_queued_songs(&mut app);
        for _ in 0..3 {
            frame_events(&ctx, &mut app, vec![]);
        }
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        let row_rect = |name: &str| {
            let prefix = format!("Play {name},");
            let bounds = tree
                .nodes
                .iter()
                .find(|(_, node)| {
                    node.role() == egui::accesskit::Role::Button
                        && node.label().is_some_and(|text| text.starts_with(&prefix))
                })
                .unwrap_or_else(|| panic!("missing row {name}"))
                .1
                .bounds()
                .unwrap();
            egui::Rect::from_min_max(
                egui::pos2(bounds.x0 as f32, bounds.y0 as f32),
                egui::pos2(bounds.x1 as f32, bounds.y1 as f32),
            )
        };
        // Drop on top of "Queued 1".
        let target_row = row_rect("Queued 1");
        let end = egui::pos2(target_row.left() + 130.0, target_row.top() + 1.0);

        let start = egui::pos2(NOW_PLAYING_COVER_X, 744.0);
        frame_events(
            &ctx,
            &mut app,
            vec![
                egui::Event::PointerMoved(start),
                egui::Event::PointerButton {
                    pos: start,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
        frame_events(
            &ctx,
            &mut app,
            vec![egui::Event::PointerMoved(start + egui::vec2(20.0, -10.0))],
        );
        let payload = egui::DragAndDrop::payload::<DragTrack>(&ctx)
            .expect("dragging the now-playing song should create a payload");
        let dropped_uri = payload.items[0].uri().to_string();

        frame_events(&ctx, &mut app, vec![egui::Event::PointerMoved(end)]);
        frame_events(
            &ctx,
            &mut app,
            vec![egui::Event::PointerButton {
                pos: end,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: egui::Modifiers::NONE,
            }],
        );

        // Above it reads before it in play when play runs up the panel,
        // after it when the next song sits just above the playing one.
        let expected = if flipped {
            vec![uris[0].clone(), dropped_uri, uris[1].clone(), uris[2].clone()]
        } else {
            vec![uris[0].clone(), uris[1].clone(), dropped_uri, uris[2].clone()]
        };
        assert_eq!(app.manual_queue, expected, "flipped {flipped}");
        app.backend.shutdown();
        }
    }

    /// Without local playback active, neither the Web API nor librespot can
    /// reorder or insert into the live queue, so a drop still just appends,
    /// exactly like before this position-aware behavior existed.
    #[test]
    fn dropping_on_the_queue_without_local_playback_still_just_appends() {
        let (ctx, mut app) = accessible_app("queue-remote-fallback");
        app.show_queue_panel = true;
        let uris = seed_queued_songs(&mut app);
        app.local_ready = false;
        assert!(!app.queue_locally_reorderable());
        for _ in 0..3 {
            frame_events(&ctx, &mut app, vec![]);
        }
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        let bounds = tree
            .nodes
            .iter()
            .find(|(_, node)| {
                node.role() == egui::accesskit::Role::Button
                    && node
                        .label()
                        .is_some_and(|text| text.starts_with("Play Queued 0,"))
            })
            .unwrap()
            .1
            .bounds()
            .unwrap();
        // Drop right on the first queued row; without local playback this
        // still appends at the end, ignoring the row it landed on.
        let end = egui::pos2(bounds.x0 as f32 + 130.0, bounds.y0 as f32 + 2.0);

        let start = egui::pos2(NOW_PLAYING_COVER_X, 744.0);
        frame_events(
            &ctx,
            &mut app,
            vec![
                egui::Event::PointerMoved(start),
                egui::Event::PointerButton {
                    pos: start,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
        frame_events(
            &ctx,
            &mut app,
            vec![egui::Event::PointerMoved(start + egui::vec2(20.0, -10.0))],
        );
        let payload = egui::DragAndDrop::payload::<DragTrack>(&ctx)
            .expect("dragging the now-playing song should create a payload");
        assert_eq!(payload.from, None, "not reorderable, so not tagged as one");
        let dropped_uri = payload.items[0].uri().to_string();

        frame_events(&ctx, &mut app, vec![egui::Event::PointerMoved(end)]);
        frame_events(
            &ctx,
            &mut app,
            vec![egui::Event::PointerButton {
                pos: end,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: egui::Modifiers::NONE,
            }],
        );

        assert_eq!(
            app.manual_queue,
            vec![
                uris[0].clone(),
                uris[1].clone(),
                uris[2].clone(),
                dropped_uri
            ],
        );
        app.backend.shutdown();
    }

    /// Pins are pins: dropping a pinned row at the top of the block
    /// reorders the pins themselves, and the rest of the shelf stays in
    /// its automatic order.
    #[test]
    fn dragging_within_the_pinned_block_reorders_it() {
        let root =
            std::env::temp_dir().join(format!("spotifast-reorder-test-{}", std::process::id()));
        let dirs = AppDirs {
            config: root.join("config"),
            state: root.join("state"),
            cache: root.join("cache"),
        };
        let ctx = egui::Context::default();
        let waker = crate::backend::Waker::default();
        waker.attach(&ctx);
        let mut app = App::new(
            &waker,
            dirs,
            Settings::default(),
            AppOptions {
                media_controls: false,
                restore_sign_in: false,
                tray: false,
                autostart: false,
            },
        );
        app.attach(&ctx);
        populate(&mut app);
        app.settings.pinned_contexts =
            vec!["spotify:playlist:pl2".into(), "spotify:playlist:pl4".into()];
        // Pins show in Spotify's order.
        app.settings.library_sort.insert(
            crate::settings::LibraryShelf::Playlists,
            crate::settings::LibrarySort::Spotify,
        );
        for _ in 0..3 {
            frame(&ctx, &mut app);
        }

        // Sweep from the top: the first slot inside the list drops the
        // dragged row above Liked Songs. Where the list begins
        // depends on the loaded fonts, so the sweep does not hardcode it.
        let mut dropped = false;
        for step in 0..40 {
            let pos = egui::pos2(120.0, 100.0 + step as f32 * 10.0);
            egui::DragAndDrop::set_payload(
                &ctx,
                DragEntry {
                    uri: "spotify:playlist:pl4".into(),
                    title: "Release Radar".into(),
                    image: None,
                },
            );
            frame_events(&ctx, &mut app, vec![egui::Event::PointerMoved(pos)]);
            frame_events(
                &ctx,
                &mut app,
                vec![egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: egui::Modifiers::NONE,
                }],
            );
            egui::DragAndDrop::clear_payload(&ctx);
            if app.settings.pinned_contexts.first().map(String::as_str)
                == Some("spotify:playlist:pl4")
            {
                dropped = true;
                break;
            }
        }
        assert!(dropped, "no sweep position landed in the pinned block");
        assert_eq!(
            app.settings.pinned_contexts,
            vec![
                "spotify:playlist:pl4".to_string(),
                crate::settings::LIKED_SONGS_KEY.to_string(),
                "spotify:playlist:pl2".to_string(),
            ],
        );
        assert!(app.settings.sidebar_order.is_empty());
        app.backend.shutdown();
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn dragging_liked_songs_in_the_custom_order_moves_it_and_it_stays() {
        use crate::settings::LIKED_SONGS_KEY;
        use egui::accesskit::Role;
        for compact in [false, true] {
            let (ctx, mut app) = accessible_app(&format!("liked-drag-{compact}"));
            app.settings.sidebar_compact = compact;
            app.rootlist.clear();
            app.settings.sidebar_order = (0..PLAYLISTS.len())
                .map(|index| format!("spotify:playlist:pl{index}"))
                .collect();
            app.settings.library_sort.insert(
                crate::settings::LibraryShelf::Playlists,
                crate::settings::LibrarySort::Local,
            );
            let row = |tree: &egui::accesskit::TreeUpdate, label: &str| {
                let bounds = tree
                    .nodes
                    .iter()
                    .find(|(_, node)| {
                        node.role() == Role::Button
                            && node.label() == Some(label)
                            && node.bounds().is_some_and(|bounds| bounds.x0 < 250.0)
                    })
                    .unwrap_or_else(|| panic!("missing sidebar row {label}"))
                    .1
                    .bounds()
                    .unwrap();
                egui::Rect::from_min_max(
                    egui::pos2(bounds.x0 as f32, bounds.y0 as f32),
                    egui::pos2(bounds.x1 as f32, bounds.y1 as f32),
                )
            };
            accessible_frame(&ctx, &mut app, vec![]);
            let tree = accessible_frame(&ctx, &mut app, vec![]);
            let source = row(&tree, "Liked Songs").center();
            let target = row(&tree, "Late night focus");
            let target = egui::pos2(source.x, target.top() + 1.0);
            accessible_frame(
                &ctx,
                &mut app,
                vec![
                    egui::Event::PointerMoved(source),
                    egui::Event::PointerButton {
                        pos: source,
                        button: egui::PointerButton::Primary,
                        pressed: true,
                        modifiers: egui::Modifiers::NONE,
                    },
                ],
            );
            accessible_frame(
                &ctx,
                &mut app,
                vec![egui::Event::PointerMoved(source + egui::vec2(12.0, 0.0))],
            );
            assert_eq!(
                egui::DragAndDrop::payload::<DragEntry>(&ctx).unwrap().uri,
                LIKED_SONGS_KEY
            );
            accessible_frame(&ctx, &mut app, vec![egui::Event::PointerMoved(target)]);
            accessible_frame(
                &ctx,
                &mut app,
                vec![egui::Event::PointerButton {
                    pos: target,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: egui::Modifiers::NONE,
                }],
            );
            let keys = |app: &App| -> Vec<String> {
                app.library_tree()
                    .iter()
                    .flat_map(|tree| tree.rows.iter())
                    .filter_map(|row| match row {
                        crate::player::RootlistEntry::Playlist(key) => Some(key.clone()),
                        _ => None,
                    })
                    .collect()
            };
            let order = keys(&app);
            let at = |key: &str| order.iter().position(|held| held == key).unwrap();
            assert_eq!(
                at(LIKED_SONGS_KEY) + 1,
                at("spotify:playlist:pl1"),
                "{order:?}"
            );
            let path = app.dirs.config.join("liked-placement.json");
            app.settings.save(&path);
            app.settings = Settings::load(&path);
            assert_eq!(keys(&app), order, "the arrangement survives a restart");
            let tree = accessible_frame(&ctx, &mut app, vec![]);
            assert!(row(&tree, "Liked Songs").top() < row(&tree, "Late night focus").top());
            let tree = accessible_frame(&ctx, &mut app, vec![]);
            let target = row(&tree, "Liked Songs").center();
            app.saved.insert("spotify:track:trk0".into(), false);
            let source = egui::pos2(NOW_PLAYING_COVER_X, 744.0);
            accessible_frame(
                &ctx,
                &mut app,
                vec![
                    egui::Event::PointerMoved(source),
                    egui::Event::PointerButton {
                        pos: source,
                        button: egui::PointerButton::Primary,
                        pressed: true,
                        modifiers: egui::Modifiers::NONE,
                    },
                ],
            );
            accessible_frame(
                &ctx,
                &mut app,
                vec![egui::Event::PointerMoved(source + egui::vec2(16.0, 0.0))],
            );
            assert_eq!(
                egui::DragAndDrop::payload::<DragTrack>(&ctx).unwrap().items[0].uri(),
                "spotify:track:trk0"
            );
            accessible_frame(&ctx, &mut app, vec![egui::Event::PointerMoved(target)]);
            accessible_frame(
                &ctx,
                &mut app,
                vec![egui::Event::PointerButton {
                    pos: target,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: egui::Modifiers::NONE,
                }],
            );
            assert_eq!(
                app.is_saved("spotify:track:trk0"),
                Some(true),
                "dropping a song on the relocated row still saves it"
            );
            assert!(app.backend.take_playlist_add_requests().is_empty());
            app.backend.shutdown();
        }
    }

    #[test]
    fn queue_and_player_drags_insert_at_the_chosen_playlist_position() {
        // Tall enough that the last row stands above the player bar under
        // pane 1's row and the playlist's header, so a drop on its lower
        // edge lands on it.
        const HEIGHT: f32 = 900.0;
        let frame_events = |ctx: &egui::Context, app: &mut App, events: Vec<egui::Event>| {
            accessible_frame_height(ctx, app, events, HEIGHT)
        };
        for from_queue in [false, true] {
            for compact in [false, true] {
                for position in [0, 1, 4] {
                    let (ctx, mut app) =
                        accessible_app(&format!("insert-drag-{from_queue}-{compact}-{position}"));
                    app.settings.tracklist_compact = compact;
                    app.show_queue_panel = from_queue;
                    app.open(Page::Playlist("pl1".into()));
                    let items = &mut app.playlist_pages.get_mut("pl1").unwrap().items;
                    items.items.truncate(4);
                    for (index, row) in items.items.iter_mut().enumerate() {
                        if let Some(PlayableItem::Track(track)) = &mut row.item {
                            track.uri = format!("spotify:track:destination{index}");
                            track.id = Some(format!("destination{index}"));
                            track.name = format!("Destination {index}");
                        }
                    }
                    items.total = Some(4);
                    items.next_offset = None;
                    items.revision += 1;
                    let queue_before: Vec<_> = app
                        .queue
                        .get()
                        .unwrap()
                        .queue
                        .iter()
                        .map(|item| item.uri().to_string())
                        .collect();
                    let manual_before = app.manual_queue.clone();
                    let playing_before = app.current_track_uri();
                    let source_item = if from_queue {
                        app.queue.get().unwrap().queue[0].clone()
                    } else {
                        app.queue.get().unwrap().currently_playing.clone().unwrap()
                    };
                    frame_events(&ctx, &mut app, vec![]);
                    let tree = frame_events(&ctx, &mut app, vec![]);
                    let row_rect = |name: &str| {
                        let prefix = format!("Play {name},");
                        let bounds = tree
                            .nodes
                            .iter()
                            .find(|(_, node)| {
                                node.role() == egui::accesskit::Role::Button
                                    && node.label().is_some_and(|text| text.starts_with(&prefix))
                            })
                            .unwrap_or_else(|| panic!("missing row {name}"))
                            .1
                            .bounds()
                            .unwrap();
                        egui::Rect::from_min_max(
                            egui::pos2(bounds.x0 as f32, bounds.y0 as f32),
                            egui::pos2(bounds.x1 as f32, bounds.y1 as f32),
                        )
                    };
                    let start = if from_queue {
                        let row = row_rect(source_item.name());
                        egui::pos2(row.left() + 80.0, row.center().y)
                    } else {
                        egui::pos2(NOW_PLAYING_COVER_X, HEIGHT - 56.0)
                    };
                    let row = row_rect(&format!("Destination {}", position.min(3)));
                    let end = egui::pos2(
                        row.left() + 130.0,
                        if position == 4 {
                            row.bottom() - 1.0
                        } else {
                            row.top() + 1.0
                        },
                    );
                    frame_events(
                        &ctx,
                        &mut app,
                        vec![
                            egui::Event::PointerMoved(start),
                            egui::Event::PointerButton {
                                pos: start,
                                button: egui::PointerButton::Primary,
                                pressed: true,
                                modifiers: egui::Modifiers::NONE,
                            },
                        ],
                    );
                    frame_events(
                        &ctx,
                        &mut app,
                        vec![egui::Event::PointerMoved(start + egui::vec2(15.0, -10.0))],
                    );
                    let payload =
                        egui::DragAndDrop::payload::<DragTrack>(&ctx).expect("real source drag");
                    assert_eq!(payload.items[0].uri(), source_item.uri());
                    assert_eq!(payload.from, None);
                    frame_events(&ctx, &mut app, vec![egui::Event::PointerMoved(end)]);
                    frame_events(
                        &ctx,
                        &mut app,
                        vec![egui::Event::PointerButton {
                            pos: end,
                            button: egui::PointerButton::Primary,
                            pressed: false,
                            modifiers: egui::Modifiers::NONE,
                        }],
                    );
                    let rows = &app.playlist_pages["pl1"].items.items;
                    assert_eq!(rows.len(), 5, "{from_queue} {compact} {position}");
                    assert_eq!(rows[position].playable().unwrap().uri(), source_item.uri());
                    let sent = app.backend.take_playlist_add_requests();
                    assert!(
                        matches!(sent.as_slice(), [crate::backend::ApiRequest::AddToPlaylist { playlist_id, position: Some(at), uris, .. }] if playlist_id == "pl1" && *at == position as u32 && uris == &[source_item.uri()])
                    );
                    assert_eq!(app.current_track_uri(), playing_before);
                    assert_eq!(app.manual_queue, manual_before);
                    assert_eq!(
                        app.queue
                            .get()
                            .unwrap()
                            .queue
                            .iter()
                            .map(|item| item.uri().to_string())
                            .collect::<Vec<_>>(),
                        queue_before
                    );
                    app.backend.shutdown();
                }
            }
        }
    }

    #[test]
    fn playlist_drop_targets_cover_empty_lists_and_preserve_editing_boundaries() {
        for mode in [
            "foreign",
            "empty",
            "multiple",
            "own-multiple",
            "readonly",
            "sorted",
            "filtered",
        ] {
            let (ctx, mut app) = accessible_app(&format!("playlist-drop-target-{mode}"));
            let mut target = track(0);
            target.name = "Drop target".into();
            target.uri = "spotify:track:destination".into();
            let rows = vec![(PlayableItem::Track(target), None, None)];
            if mode == "sorted" {
                app.table_sorts.insert(
                    Page::Playlist("pl1".into()),
                    crate::model::TableSort {
                        column: crate::model::SortColumn::Title,
                        ascending: true,
                    },
                );
            }
            let draw = |app: &mut App, events, empty| {
                let mut output = ctx.run_ui(
                    egui::RawInput {
                        screen_rect: Some(egui::Rect::from_min_size(
                            egui::Pos2::ZERO,
                            egui::vec2(760.0, 620.0),
                        )),
                        events,
                        ..Default::default()
                    },
                    |ui| {
                        crate::ui::collection::table(
                            app,
                            ui,
                            crate::ui::collection::Table {
                                pagination: None,
                                items: if empty { &[] } else { &rows },
                                row_offset: if mode == "empty" { 0 } else { 100 },
                                context: crate::model::RowContext::Context {
                                    uri: "spotify:playlist:pl1".into(),
                                    editable_playlist: (mode != "readonly")
                                        .then(|| ("pl1".into(), None)),
                                },
                                show_album: false,
                                show_cover: true,
                                show_added: false,
                                show_added_by: false,
                                show_plays: false,
                                page: Page::Playlist("pl1".into()),
                                loading: false,
                                error: None,
                                can_load_more: false,
                                filter: if mode == "filtered" {
                                    "Drop target"
                                } else {
                                    ""
                                },
                                items_revision: u64::from(empty),
                                plays_shown_rows: false,
                            },
                        );
                    },
                );
                output.textures_delta.clear();
                output.platform_output.accesskit_update.unwrap()
            };
            draw(&mut app, vec![], false);
            let tree = draw(&mut app, vec![], false);
            let bounds = tree
                .nodes
                .iter()
                .find(|(_, node)| {
                    node.label()
                        .is_some_and(|label| label.starts_with("Play Drop target,"))
                })
                .unwrap()
                .1
                .bounds()
                .unwrap();
            let end = egui::pos2(
                bounds.x0 as f32 + 140.0,
                if mode == "empty" {
                    400.0
                } else {
                    bounds.y0 as f32 + 2.0
                },
            );
            let dragged =
                app.queue.get().unwrap().queue[..if matches!(mode, "multiple" | "own-multiple") {
                    2
                } else {
                    1
                }]
                    .to_vec();
            let expected: Vec<_> = dragged.iter().map(|item| item.uri().to_string()).collect();
            egui::DragAndDrop::set_payload(
                &ctx,
                DragTrack {
                    title: dragged[0].name().into(),
                    image: None,
                    items: dragged,
                    from: (mode == "foreign").then(|| ("pl2".into(), 5)),
                    source_playlist: match mode {
                        "foreign" => Some("pl2".into()),
                        "own-multiple" => Some("pl1".into()),
                        _ => None,
                    },
                },
            );
            draw(
                &mut app,
                vec![
                    egui::Event::PointerMoved(end),
                    egui::Event::PointerButton {
                        pos: end,
                        button: egui::PointerButton::Primary,
                        pressed: true,
                        modifiers: egui::Modifiers::NONE,
                    },
                ],
                mode == "empty",
            );
            app.actions.clear();
            draw(
                &mut app,
                vec![egui::Event::PointerButton {
                    pos: end,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: egui::Modifiers::NONE,
                }],
                mode == "empty",
            );
            if matches!(mode, "foreign" | "empty" | "multiple") {
                assert!(
                    matches!(app.actions.as_slice(), [Action::InsertInPlaylist { playlist_id, position, items }] if playlist_id == "pl1" && *position == if mode == "empty" { 0 } else { 100 } && items.iter().map(PlayableItem::uri).collect::<Vec<_>>() == expected),
                    "{mode}: {:?}",
                    app.actions
                );
            } else {
                assert!(
                    !app.actions.iter().any(|action| matches!(
                        action,
                        Action::InsertInPlaylist { .. } | Action::MoveInPlaylist { .. }
                    )),
                    "{mode}"
                );
            }
            app.backend.shutdown();
        }
    }

    #[test]
    fn dragging_at_playlist_edges_reaches_rows_beyond_the_viewport() {
        for compact in [false, true] {
            for upwards in [false, true] {
                let (ctx, mut app) = accessible_app(&format!("drag-scroll-{compact}-{upwards}"));
                app.settings.tracklist_compact = compact;
                app.open(Page::Playlist("pl1".into()));
                let items = &mut app.playlist_pages.get_mut("pl1").unwrap().items.items;
                let count = items.len();
                assert!(count > 20);
                for (index, name) in [(0, "First song"), (count - 1, "Last song")] {
                    if let Some(PlayableItem::Track(track)) = &mut items[index].item {
                        track.name = name.into();
                    }
                }
                let from = if upwards { count - 1 } else { 0 };
                let dragged_uri = items[from].playable().unwrap().uri().to_string();
                let mut time = 0.0;
                let mut draw = |app: &mut App, events, offset: Option<f32>| {
                    time += 1.0 / 60.0;
                    let mut result = None;
                    let mut output = ctx.run_ui(
                        egui::RawInput {
                            screen_rect: Some(egui::Rect::from_min_size(
                                egui::Pos2::ZERO,
                                egui::vec2(760.0, 620.0),
                            )),
                            time: Some(time),
                            events,
                            ..Default::default()
                        },
                        |ui| {
                            let mut scroll = egui::ScrollArea::vertical()
                                .id_salt("drag-scroll-playlist")
                                .auto_shrink([false, false]);
                            if let Some(offset) = offset {
                                scroll = scroll.vertical_scroll_offset(offset);
                            }
                            let shown = scroll
                                .show(ui, |ui| crate::ui::collection::playlist(app, ui, "pl1"));
                            result = Some((shown.state.offset.y, shown.inner_rect));
                        },
                    );
                    output.textures_delta.clear();
                    let (offset, viewport) = result.unwrap();
                    (
                        offset,
                        viewport,
                        output.platform_output.accesskit_update.unwrap(),
                    )
                };
                let row = |tree: &egui::accesskit::TreeUpdate, name: &str| {
                    let prefix = format!("Play {name},");
                    let bounds = tree
                        .nodes
                        .iter()
                        .find(|(_, node)| {
                            node.role() == egui::accesskit::Role::Button
                                && node.label().is_some_and(|label| label.starts_with(&prefix))
                        })
                        .unwrap_or_else(|| panic!("missing {name}"))
                        .1
                        .bounds()
                        .unwrap();
                    egui::Rect::from_min_max(
                        egui::pos2(bounds.x0 as f32, bounds.y0 as f32),
                        egui::pos2(bounds.x1 as f32, bounds.y1 as f32),
                    )
                };
                draw(
                    &mut app,
                    vec![],
                    Some(if upwards { 100_000.0 } else { 0.0 }),
                );
                let (start, viewport, tree) = draw(&mut app, vec![], None);
                let source = row(&tree, if upwards { "Last song" } else { "First song" });
                let pos = egui::pos2(source.left() + 160.0, source.top() + 18.0);
                assert!(viewport.contains(pos));
                draw(
                    &mut app,
                    vec![
                        egui::Event::PointerMoved(pos),
                        egui::Event::PointerButton {
                            pos,
                            button: egui::PointerButton::Primary,
                            pressed: true,
                            modifiers: egui::Modifiers::NONE,
                        },
                    ],
                    None,
                );
                draw(
                    &mut app,
                    vec![egui::Event::PointerMoved(pos + egui::vec2(12.0, 0.0))],
                    None,
                );
                assert!(
                    egui::DragAndDrop::has_payload_of_type::<DragTrack>(&ctx),
                    "the row must start a real drag"
                );
                let edge = egui::pos2(
                    pos.x,
                    if upwards {
                        viewport.top() + 2.0
                    } else {
                        viewport.bottom() - 2.0
                    },
                );
                draw(&mut app, vec![egui::Event::PointerMoved(edge)], None);
                for _ in 0..30 {
                    draw(&mut app, vec![], None);
                }
                let (moved, _, _) = draw(&mut app, vec![], None);
                assert!(
                    if upwards {
                        start - moved > 200.0
                    } else {
                        moved - start > 200.0
                    },
                    "holding a stationary pointer at an edge must scroll"
                );
                draw(
                    &mut app,
                    vec![egui::Event::PointerMoved(viewport.center())],
                    None,
                );
                let (paused, _, _) = draw(&mut app, vec![], None);
                for _ in 0..10 {
                    draw(&mut app, vec![], None);
                }
                let (still, _, _) = draw(&mut app, vec![], None);
                assert_eq!(paused, still, "leaving the edge stops scrolling");
                draw(&mut app, vec![egui::Event::PointerMoved(edge)], None);
                for _ in 0..300 {
                    draw(&mut app, vec![], None);
                }
                let (_, _, tree) = draw(&mut app, vec![], None);
                let target = row(&tree, if upwards { "First song" } else { "Last song" });
                let pos = egui::pos2(
                    pos.x,
                    if upwards {
                        target.top() + 1.0
                    } else {
                        target.bottom() - 1.0
                    },
                );
                draw(&mut app, vec![egui::Event::PointerMoved(pos)], None);
                app.actions.clear();
                draw(
                    &mut app,
                    vec![egui::Event::PointerButton {
                        pos,
                        button: egui::PointerButton::Primary,
                        pressed: false,
                        modifiers: egui::Modifiers::NONE,
                    }],
                    None,
                );
                assert!(
                    matches!(app.actions.as_slice(), [Action::MoveInPlaylist { playlist_id, from: actual_from, to }] if playlist_id == "pl1" && *actual_from == from as u32 && *to == if upwards { 0 } else { count as u32 })
                );
                for action in std::mem::take(&mut app.actions) {
                    app.apply(action, &ctx);
                }
                let items = &app.playlist_pages["pl1"].items.items;
                assert_eq!(
                    items[if upwards { 0 } else { count - 1 }]
                        .playable()
                        .unwrap()
                        .uri(),
                    dragged_uri
                );
                app.backend.shutdown();
            }
        }
    }

    #[test]
    fn dragging_a_library_entry_scrolls_to_offscreen_playlists() {
        use egui::accesskit::Role;
        for compact in [false, true] {
            let (ctx, mut app) = accessible_app(&format!("sidebar-drag-scroll-{compact}"));
            app.settings.sidebar_compact = compact;
            app.rootlist.clear();
            app.settings.pinned_contexts.clear();
            let playlists: Vec<_> = (0..60)
                .map(|index| {
                    let mut playlist = playlist(1);
                    playlist.id = format!("target{index}");
                    playlist.uri = format!("spotify:playlist:target{index}");
                    playlist.name = format!("Target {index}");
                    playlist
                })
                .collect();
            app.settings.sidebar_order = playlists
                .iter()
                .map(|playlist| playlist.uri.clone())
                .collect();
            app.library.playlists = Loadable::Loaded(playlists);
            let original = app.settings.sidebar_order.clone();
            accessible_frame(&ctx, &mut app, vec![]);
            let tree = accessible_frame(&ctx, &mut app, vec![]);
            let first = accessible_node(&tree, "Target 0", Role::Button);
            let bounds = tree
                .nodes
                .iter()
                .find(|(id, _)| *id == first)
                .unwrap()
                .1
                .bounds()
                .unwrap();
            let pos = egui::pos2(100.0, ((bounds.y0 + bounds.y1) / 2.0) as f32);
            accessible_frame(
                &ctx,
                &mut app,
                vec![
                    egui::Event::PointerMoved(pos),
                    egui::Event::PointerButton {
                        pos,
                        button: egui::PointerButton::Primary,
                        pressed: true,
                        modifiers: egui::Modifiers::NONE,
                    },
                ],
            );
            accessible_frame(
                &ctx,
                &mut app,
                vec![egui::Event::PointerMoved(pos + egui::vec2(12.0, 0.0))],
            );
            assert!(egui::DragAndDrop::has_payload_of_type::<DragEntry>(&ctx));
            accessible_frame(
                &ctx,
                &mut app,
                vec![egui::Event::PointerMoved(egui::pos2(
                    112.0,
                    800.0 - crate::settings::PLAYER_BAR_HEIGHTS.0 - 14.0,
                ))],
            );
            for _ in 0..400 {
                accessible_frame(&ctx, &mut app, vec![]);
            }
            let tree = accessible_frame(&ctx, &mut app, vec![]);
            accessible_node(&tree, "Target 59", Role::Button);
            assert_eq!(
                app.settings.sidebar_order, original,
                "scrolling alone must not reorder entries"
            );
            egui::DragAndDrop::clear_payload(&ctx);
            app.backend.shutdown();
        }
    }

    /// Dragging a row within an owned playlist's table moves it through
    /// the same MoveInPlaylist action the menu's move items use: the slot
    /// is Spotify's insert-before, which the handler mirrors locally
    /// before asking the server.
    #[test]
    fn dragging_a_row_within_a_playlist_reorders_it() {
        let root = std::env::temp_dir().join(format!("spotifast-move-test-{}", std::process::id()));
        let dirs = AppDirs {
            config: root.join("config"),
            state: root.join("state"),
            cache: root.join("cache"),
        };
        let ctx = egui::Context::default();
        let waker = crate::backend::Waker::default();
        waker.attach(&ctx);
        let mut app = App::new(
            &waker,
            dirs,
            Settings::default(),
            AppOptions {
                media_controls: false,
                restore_sign_in: false,
                tray: false,
                autostart: false,
            },
        );
        app.attach(&ctx);
        populate(&mut app);
        app.open(Page::Playlist("pl1".into()));
        for _ in 0..3 {
            frame(&ctx, &mut app);
        }
        let order = |app: &App| -> Vec<String> {
            app.playlist_pages["pl1"]
                .items
                .items
                .iter()
                .filter_map(|item| item.playable().map(|playable| playable.uri().to_string()))
                .collect()
        };
        let original = order(&app);
        let from = 5usize;
        let held = |from: usize, uri: &str| DragTrack {
            title: "Closer".into(),
            image: None,
            items: vec![PlayableItem::Track(Track {
                uri: uri.to_string(),
                name: "Closer".into(),
                ..Default::default()
            })],
            from: Some(("pl1".into(), from as u32)),
            source_playlist: Some("pl1".into()),
        };

        // Sweep the held row down the page; above the table nothing
        // bites, and the first slot inside it lands the row above its old
        // place. Where the table begins depends on the loaded fonts, so
        // the sweep does not hardcode it.
        let mut landed = None;
        for step in 0..45 {
            let pos = egui::pos2(700.0, 120.0 + step as f32 * 15.0);
            egui::DragAndDrop::set_payload(&ctx, held(from, &original[from]));
            frame_events(&ctx, &mut app, vec![egui::Event::PointerMoved(pos)]);
            frame_events(
                &ctx,
                &mut app,
                vec![egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: egui::Modifiers::NONE,
                }],
            );
            egui::DragAndDrop::clear_payload(&ctx);
            if app.playlist_busy {
                landed = Some(pos);
                break;
            }
        }
        let landed = landed.expect("no sweep position landed inside the table");
        let drop_at = |ctx: &egui::Context, app: &mut App, payload: DragTrack| {
            egui::DragAndDrop::set_payload(ctx, payload);
            frame_events(ctx, app, vec![egui::Event::PointerMoved(landed)]);
            frame_events(
                ctx,
                app,
                vec![egui::Event::PointerButton {
                    pos: landed,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: egui::Modifiers::NONE,
                }],
            );
            egui::DragAndDrop::clear_payload(ctx);
        };
        // The handler mirrored the move locally: the dragged row moved
        // up, everything else kept its order.
        let now = order(&app);
        let to = now
            .iter()
            .position(|uri| *uri == original[from])
            .expect("the dragged row vanished");
        assert!(to < from, "the row should have moved up, not to {to}");
        let mut expected = original.clone();
        let moved = expected.remove(from);
        expected.insert(to, moved);
        assert_eq!(now, expected);

        // Dropping the row on the same slot again moves nothing: the slot
        // is insert-before, so a row's own edges are a no-op. A slot sent
        // one row out would move it here.
        app.playlist_busy = false;
        drop_at(&ctx, &mut app, held(to, &expected[to]));
        assert!(!app.playlist_busy, "a row dropped on its own slot moved");
        assert_eq!(order(&app), expected);

        // A sorted view refuses the move: positions on screen no longer
        // match the server's.
        app.table_sorts.insert(
            Page::Playlist("pl1".into()),
            TableSort {
                column: SortColumn::Title,
                ascending: true,
            },
        );
        frame(&ctx, &mut app);
        drop_at(&ctx, &mut app, held(to, &expected[to]));
        assert!(!app.playlist_busy, "a sorted view accepted a move");
        assert_eq!(order(&app), expected);
        app.backend.shutdown();
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn sorted_playlist_view_keeps_remove_but_not_moves() {
        let (ctx, mut app) = accessible_app("sorted-remove-menu");
        app.backend.set_offline(true);
        let item = PlayableItem::Track(track(0));
        let uri = item.uri().to_string();
        let editable = Some(("pl1".to_string(), None));
        let unsorted = RowContext::Context {
            uri: "spotify:playlist:pl1".into(),
            editable_playlist: editable.clone(),
        };
        let sorted = RowContext::View {
            uris: Arc::from([uri.clone()]),
            context_uri: "spotify:playlist:pl1".into(),
            editable_playlist: editable.clone(),
        };
        let paint = |ctx: &egui::Context,
                     app: &mut App,
                     item: &PlayableItem,
                     context: &RowContext,
                     events: Vec<egui::Event>| {
            let mut output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(760.0, 620.0),
                    )),
                    events,
                    ..Default::default()
                },
                |ui| {
                    crate::ui::widgets::item_menu(ui, app, item, Some(context), Some(1));
                },
            );
            output.textures_delta.clear();
            menu_text(&output)
        };
        // The unsorted menu offers positional moves and removal.
        let painted = paint(&ctx, &mut app, &item, &unsorted, vec![]);
        for label in ["Move up", "Move down", "Remove from this playlist"] {
            assert!(
                painted.iter().any(|(text, _)| text == label),
                "unsorted menu is missing {label}"
            );
        }
        // A sorted view keeps the URI-based removal but drops the
        // positional moves: screen positions no longer match the server's.
        let painted = paint(&ctx, &mut app, &item, &sorted, vec![]);
        assert!(
            painted
                .iter()
                .any(|(text, _)| text == "Remove from this playlist"),
            "sorted menu lost its removal"
        );
        for label in ["Move up", "Move down"] {
            assert!(
                !painted.iter().any(|(text, _)| text == label),
                "sorted menu must not offer {label}"
            );
        }
        // Clicking the sorted removal removes that song by URI.
        let remove = painted
            .iter()
            .find(|(text, _)| text == "Remove from this playlist")
            .unwrap()
            .1
            .center();
        app.actions.clear();
        paint(
            &ctx,
            &mut app,
            &item,
            &sorted,
            pointer_click(remove, egui::PointerButton::Primary),
        );
        assert!(
            matches!(app.actions.as_slice(), [Action::RemoveFromPlaylist { playlist_id, uris, .. }] if playlist_id == "pl1" && uris == std::slice::from_ref(&uri))
        );
        // A view without edit rights offers no removal at all.
        let readonly = RowContext::View {
            uris: Arc::from([uri.clone()]),
            context_uri: "spotify:playlist:pl1".into(),
            editable_playlist: None,
        };
        let painted = paint(&ctx, &mut app, &item, &readonly, vec![]);
        assert!(
            !painted
                .iter()
                .any(|(text, _)| text == "Remove from this playlist"),
            "a read-only view must not offer removal"
        );
        // The multi-select menu removes the whole selection by URI too.
        let songs = vec![PlayableItem::Track(track(0)), PlayableItem::Track(track(1))];
        let frame = |ctx: &egui::Context,
                     app: &mut App,
                     songs: &[PlayableItem],
                     events: Vec<egui::Event>| {
            let mut output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(760.0, 620.0),
                    )),
                    events,
                    ..Default::default()
                },
                |ui| {
                    crate::ui::widgets::picked_menu(
                        ui,
                        app,
                        songs,
                        &[],
                        Some(&("pl1".to_string(), None)),
                    );
                },
            );
            output.textures_delta.clear();
            menu_text(&output)
        };
        let text = frame(&ctx, &mut app, &songs, vec![]);
        let remove = text
            .iter()
            .find(|(text, _)| text == "Remove from this playlist")
            .expect("multi-select menu lost its removal")
            .1
            .center();
        app.actions.clear();
        frame(
            &ctx,
            &mut app,
            &songs,
            pointer_click(remove, egui::PointerButton::Primary),
        );
        let expected: Vec<String> = songs.iter().map(|song| song.uri().to_string()).collect();
        assert!(
            matches!(app.actions.as_slice(), [Action::RemoveFromPlaylist { playlist_id, uris, .. }] if playlist_id == "pl1" && *uris == expected)
        );
        app.backend.shutdown();
    }

    /// The custom order is a setting like any other: it survives the trip
    /// through the settings file, and older files without it stay in the
    /// automatic order.
    #[test]
    fn custom_sidebar_order_round_trips_through_settings() {
        let settings = Settings {
            sidebar_order: vec![
                "spotify:playlist:pl4".to_string(),
                "spotify:playlist:pl0".to_string(),
            ],
            ..Settings::default()
        };
        let json = serde_json::to_string(&settings).unwrap();
        let restored: Settings = serde_json::from_str(&json).unwrap();
        assert_eq!(restored.sidebar_order, settings.sidebar_order);
        let older: Settings = serde_json::from_str("{}").unwrap();
        assert!(older.sidebar_order.is_empty());
    }

    /// Clicking the search icon in the library header reveals and focuses
    /// the sidebar search field.
    #[test]
    fn clicking_search_in_library_shelf_focuses_search_field() {
        let root = std::env::temp_dir().join(format!(
            "spotifast-sidebar-search-focus-test-{}",
            std::process::id()
        ));
        let dirs = AppDirs {
            config: root.join("config"),
            state: root.join("state"),
            cache: root.join("cache"),
        };
        let ctx = egui::Context::default();
        ctx.enable_accesskit();
        let waker = crate::backend::Waker::default();
        waker.attach(&ctx);
        let mut app = App::new(
            &waker,
            dirs,
            Settings::default(),
            AppOptions {
                media_controls: false,
                restore_sign_in: false,
                tray: false,
                autostart: false,
            },
        );
        app.attach(&ctx);
        populate(&mut app);

        // Use the button's actual bounds: the header can gain controls
        // without changing which button this pointer test exercises.
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        let search = accessible_node(&tree, "Search Your Library", egui::accesskit::Role::Button);
        let bounds = tree
            .nodes
            .iter()
            .find(|(id, _)| *id == search)
            .and_then(|(_, node)| node.bounds())
            .expect("Search Your Library bounds");
        let search_pos = egui::pos2(
            ((bounds.x0 + bounds.x1) / 2.0) as f32,
            ((bounds.y0 + bounds.y1) / 2.0) as f32,
        );

        // Click on the search button in the Library shelf header.
        frame_events(
            &ctx,
            &mut app,
            vec![
                egui::Event::PointerMoved(search_pos),
                egui::Event::PointerButton {
                    pos: search_pos,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: egui::Modifiers::NONE,
                },
                egui::Event::PointerButton {
                    pos: search_pos,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );

        // Advance one frame so the focused widget processes events.
        frame(&ctx, &mut app);

        // Verify the search field is shown and has keyboard focus.
        let search_id = egui::Id::new(("sidebar-search", false));
        let has_focus = ctx.memory(|m| m.has_focus(search_id));
        assert!(
            has_focus,
            "sidebar-search must have keyboard focus after clicking the search icon"
        );

        app.backend.shutdown();
        let _ = std::fs::remove_dir_all(root);
    }

    /// The badges at the right end of the top bar sit in a right-to-left
    /// layout, which does not wrap and does not clip: anything that does not
    /// fit marches left over the search field. Draw the real bar and check
    /// that it never does.
    #[test]
    fn the_top_bar_badges_never_cover_the_search_field() {
        use crate::updates::{DownloadState, Installation, Kind, Prepared};
        use egui::accesskit::{Action as AccessibleAction, Role};
        // `widgets::search_field` insets its text this far from the pill's
        // right edge, so the pill reaches past the rect the field reports.
        const FIELD_RIGHT_INSET: f32 = 30.0;
        let (ctx, mut app) = accessible_app("topbar-badges");
        app.open(Page::Playlist("pl1".into()));
        for panel in [None, Some("queue"), Some("lyrics")] {
            app.show_queue_panel = panel == Some("queue");
            app.show_lyrics_panel = panel == Some("lyrics");
            for (label, state) in [
                (None, DownloadState::Idle),
                (Some("Update to 9.9.9"), DownloadState::Idle),
                (
                    Some("Downloading update…"),
                    DownloadState::Downloading {
                        received: 1,
                        total: 2,
                    },
                ),
                (
                    Some("Update ready"),
                    DownloadState::Ready(Box::new(Prepared::sample(
                        Installation {
                            executable: "/test/spotifast".into(),
                            kind: Kind::Portable,
                        },
                        "9.9.9",
                    ))),
                ),
            ] {
                app.update_download = state;
                app.update = label.map(|_| crate::updates::Release {
                    version: "9.9.9".into(),
                    url: "https://example.invalid/releases".into(),
                    published_at: None,
                });
                // Keep the original 760-point coverage without a right panel,
                // and the reported 1080-point size with one. Full-height panel
                // placement at 760 points is checked independently below.
                let widths: &[f32] = if panel.is_some() {
                    &[1080.0, 1120.0, 1200.0, 1280.0, 1440.0, 1600.0, 1920.0]
                } else {
                    &[
                        760.0, 800.0, 860.0, 900.0, 1000.0, 1080.0, 1200.0, 1280.0, 1440.0, 1600.0,
                        1920.0,
                    ]
                };
                for &width in widths {
                    let narrowest = width == widths[0];
                    let mut draw = || {
                        let mut output = ctx.run_ui(
                            egui::RawInput {
                                screen_rect: Some(egui::Rect::from_min_size(
                                    egui::Pos2::ZERO,
                                    egui::vec2(width, 620.0),
                                )),
                                ..Default::default()
                            },
                            |ui| app.frame_ui(ui),
                        );
                        output.textures_delta.clear();
                        output
                            .platform_output
                            .accesskit_update
                            .expect("screen-reader tree")
                    };
                    // The first frame settles the new window size.
                    draw();
                    let tree = draw();
                    let badge = |label: &str| {
                        tree.nodes
                            .iter()
                            .find(|(_, node)| {
                                node.role() == Role::Button
                                    && node.label().is_some_and(|name| name.starts_with(label))
                            })
                            .and_then(|(_, node)| node.bounds())
                            .map(|bounds| bounds.x0 as f32)
                    };
                    let field = ctx
                        .read_response(egui::Id::new("global-search"))
                        .expect("the search field")
                        .rect
                        .right()
                        + FIELD_RIGHT_INSET;
                    // Collapsed to an icon a badge keeps its label for a screen
                    // reader, so it is found at every width.
                    let device = badge("Playing on").expect("the device badge");
                    assert!(
                        device >= field,
                        "the device badge covers {} px of the search field at {width} px",
                        field - device
                    );
                    if let Some(label) = label {
                        let release = badge(label).expect("the update badge");
                        assert!(
                            release >= field,
                            "the update badge covers {} px of the search field at {width} px",
                            field - release
                        );
                        if narrowest {
                            let button = accessible_node(&tree, label, Role::Button);
                            let mut output = ctx.run_ui(
                                egui::RawInput {
                                    screen_rect: Some(egui::Rect::from_min_size(
                                        egui::Pos2::ZERO,
                                        egui::vec2(width, 620.0),
                                    )),
                                    events: vec![accessible_action(
                                        button,
                                        AccessibleAction::Click,
                                        None,
                                    )],
                                    ..Default::default()
                                },
                                |ui| app.frame_ui(ui),
                            );
                            output.textures_delta.clear();
                            assert!(
                                app.show_update,
                                "the collapsed {label} badge must open the updater"
                            );
                            app.show_update = false;
                        }
                    }
                }
            }
        }
        app.backend.shutdown();
    }
    /// The device popup lists this computer's audio outputs on request,
    /// by name, and writes the chosen one's id to `audio_device`; System
    /// default clears it (#963).
    #[test]
    fn the_device_popup_chooses_this_computers_audio_output() {
        use egui::accesskit::{Action as AccessibleAction, Role};
        let (ctx, mut app) = accessible_app("audio-outputs");
        app.show_devices = true;
        app.settings.audio_device = None;
        app.output_devices = Loadable::Loaded(demo_outputs()[..2].to_vec());
        let click = |ctx: &egui::Context, app: &mut App, label: &str| {
            let tree = accessible_frame(ctx, app, vec![]);
            let node = accessible_node(&tree, label, Role::Button);
            accessible_frame(
                ctx,
                app,
                vec![accessible_action(node, AccessibleAction::Click, None)],
            );
        };
        let listed = |ctx: &egui::Context, app: &mut App, label: &str| {
            accessible_frame(ctx, app, vec![])
                .nodes
                .iter()
                .any(|(_, node)| node.label() == Some(label))
        };
        let voicemeeter = "VoiceMeeter Input (VB-Audio VoiceMeeter VAIO)";
        accessible_frame(&ctx, &mut app, vec![]);
        assert!(
            !listed(&ctx, &mut app, voicemeeter),
            "listed only on request"
        );
        click(&ctx, &mut app, "Audio output");
        assert!(listed(&ctx, &mut app, "System default"));
        assert!(
            app.output_devices.get().is_some(),
            "an earlier list stays while it is read again"
        );
        click(&ctx, &mut app, voicemeeter);
        accessible_frame(&ctx, &mut app, vec![]);
        let voicemeeter_id = demo_outputs()[1].id.as_str().to_string();
        assert_eq!(app.settings.audio_device, Some(voicemeeter_id.clone()));
        assert!(listed(&ctx, &mut app, voicemeeter), "shown by its name");
        assert!(!listed(&ctx, &mut app, &voicemeeter_id));
        click(&ctx, &mut app, "System default");
        accessible_frame(&ctx, &mut app, vec![]);
        assert_eq!(app.settings.audio_device, None);
        app.backend.shutdown();
    }

    /// A name an older build saved shows as that device, chosen, and gives
    /// way to its id once playback opened on it; a name no output has, such
    /// as an ALSA one from before PipeWire's host, stays listed as saved.
    #[test]
    fn an_old_saved_output_name_shows_and_becomes_its_id() {
        let (ctx, mut app) = accessible_app("audio-outputs");
        app.show_devices = true;
        app.output_devices = Loadable::Loaded(demo_outputs());
        let speakers = demo_outputs()[0].clone();
        app.settings.audio_device = Some(speakers.name.clone());
        accessible_frame(&ctx, &mut app, vec![]);
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        let node = accessible_node(&tree, "Audio output", egui::accesskit::Role::Button);
        accessible_frame(
            &ctx,
            &mut app,
            vec![accessible_action(
                node,
                egui::accesskit::Action::Click,
                None,
            )],
        );
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        let rows = tree
            .nodes
            .iter()
            .filter(|(_, node)| node.label() == Some(speakers.name.as_str()))
            .count();
        assert_eq!(
            rows, 1,
            "the saved name is the listed device, not a row of its own"
        );

        // Another choice made meanwhile is kept.
        app.settings.audio_device = Some("other".into());
        app.on_audio_device_found(&speakers.name, speakers.id.as_str().into());
        assert_eq!(app.settings.audio_device.as_deref(), Some("other"));
        app.settings.audio_device = Some(speakers.name.clone());
        app.on_audio_device_found(&speakers.name, speakers.id.as_str().into());
        assert_eq!(
            app.settings.audio_device.as_deref(),
            Some(speakers.id.as_str())
        );

        app.settings.audio_device = Some("PipeWire Sound Server".into());
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        assert!(
            tree.nodes
                .iter()
                .any(|(_, node)| node.label() == Some("PipeWire Sound Server"))
        );
        app.backend.shutdown();
    }

    /// Clicking a page's header cover shows Spotify's largest artwork, and a
    /// click on it, a click beside it, or Esc closes it (#586). Liked Songs'
    /// drawn cover has nothing to enlarge.
    #[test]
    fn clicking_a_header_cover_enlarges_it_until_any_click_or_escape() {
        use egui::accesskit::{Action as AccessibleAction, Role};
        let (ctx, mut app) = accessible_app("cover-art");
        let open = |ctx: &egui::Context, app: &mut App| {
            let tree = accessible_frame(ctx, app, vec![]);
            let cover = accessible_node(&tree, "Enlarge cover", Role::Button);
            accessible_frame(
                ctx,
                app,
                vec![accessible_action(cover, AccessibleAction::Click, None)],
            );
            let Some(Dialog::CoverArt { url, title, .. }) = &app.dialog else {
                panic!("the cover opens enlarged: {:?}", app.dialog);
            };
            assert!(url.ends_with("/640/640"), "the largest artwork: {url}");
            assert_eq!(title, "Late night focus");
            // The modal's first frame only measures it.
            accessible_frame(ctx, app, vec![]);
            accessible_frame(ctx, app, vec![])
        };
        app.open(Page::Playlist("pl1".into()));
        accessible_frame(&ctx, &mut app, vec![]);
        let centre = egui::pos2(640.0, 400.0);
        for close in [
            pointer_click(centre, egui::PointerButton::Primary),
            pointer_click(egui::pos2(8.0, 8.0), egui::PointerButton::Primary),
            vec![egui::Event::Key {
                key: egui::Key::Escape,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            }],
        ] {
            let tree = open(&ctx, &mut app);
            accessible_node(&tree, "Late night focus", Role::Image);
            accessible_frame(&ctx, &mut app, close);
            accessible_frame(&ctx, &mut app, vec![]);
            assert!(app.dialog.is_none(), "it closes");
            assert_eq!(app.page(), &Page::Playlist("pl1".into()), "on its page");
        }
        app.open(Page::LikedSongs);
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        assert!(
            !tree
                .nodes
                .iter()
                .any(|(_, node)| node.label() == Some("Enlarge cover")),
            "Liked Songs has no artwork to enlarge"
        );
        app.backend.shutdown();
    }

    #[test]
    fn saved_toggles_stay_green_while_hovered() {
        // alb0 is saved, its first song is liked, and so is the song in
        // the player bar, so all three save toggles show their on state.
        type Pick = fn(&egui::accesskit::Rect) -> bool;
        let targets: [(&str, &str, Pick); 3] = [
            ("album header", "Remove from Your Library", |_| true),
            ("song row", "Remove from Liked Songs", |b| b.y1 < 700.0),
            ("player bar", "Add to playlist", |b| b.y0 > 700.0),
        ];
        for theme in ["dark", "light"] {
            for (place, label, pick) in targets {
                let (ctx, mut app) = accessible_app(&format!("saved-hover-{theme}"));
                app.open(Page::Album("alb0".into()));
                app.settings.theme = if theme == "light" {
                    crate::settings::ThemeChoice::Light
                } else {
                    crate::settings::ThemeChoice::Dark
                };
                app.actions.push(Action::SettingsChanged);
                let mut frame = |events| {
                    let mut output = ctx.run_ui(
                        egui::RawInput {
                            screen_rect: Some(egui::Rect::from_min_size(
                                egui::Pos2::ZERO,
                                egui::vec2(1280.0, 800.0),
                            )),
                            events,
                            ..Default::default()
                        },
                        |ui| app.frame_ui(ui),
                    );
                    output.textures_delta.clear();
                    output
                };
                frame(vec![]);
                let tree = frame(vec![])
                    .platform_output
                    .accesskit_update
                    .expect("screen-reader tree");
                let bounds = tree
                    .nodes
                    .iter()
                    .filter(|(_, node)| {
                        node.label() == Some(label) && node.role() == egui::accesskit::Role::Button
                    })
                    .filter_map(|(_, node)| node.bounds())
                    .find(pick)
                    .unwrap_or_else(|| panic!("missing {place} {label:?}"));
                let centre = egui::pos2(
                    (bounds.x0 + bounds.x1) as f32 / 2.0,
                    (bounds.y0 + bounds.y1) as f32 / 2.0,
                );
                frame(vec![egui::Event::PointerMoved(centre)]);
                let output = frame(vec![egui::Event::PointerMoved(centre)]);
                // Icons are textured rects tinted by their fill.
                let tints: Vec<_> = output
                    .shapes
                    .iter()
                    .filter_map(|shape| match &shape.shape {
                        egui::Shape::Rect(rect)
                            if rect.brush.is_some() && rect.rect.contains(centre) =>
                        {
                            Some(rect.fill)
                        }
                        _ => None,
                    })
                    .collect();
                assert!(
                    tints.contains(&app.palette.accent_hover),
                    "a hovered {place} button in {theme} must still look saved: {tints:?}"
                );
                assert!(!tints.contains(&app.palette.text), "{place} in {theme}");
                app.backend.shutdown();
            }
        }
    }

    #[test]
    fn side_panels_fill_the_height_between_the_top_bar_and_the_player() {
        for theme in ["dark", "light"] {
            let (ctx, mut app) = accessible_app(&format!("full-height-panels-{theme}"));
            app.open(Page::Playlist("pl1".into()));
            app.settings.theme = if theme == "light" {
                crate::settings::ThemeChoice::Light
            } else {
                crate::settings::ThemeChoice::Dark
            };
            app.actions.push(Action::SettingsChanged);
            for panel in ["queue", "lyrics"] {
                app.show_queue_panel = panel == "queue";
                app.show_lyrics_panel = panel == "lyrics";
                for width in [760.0, 1080.0, 1600.0] {
                    for _ in 0..3 {
                        let mut output = ctx.run_ui(
                            egui::RawInput {
                                screen_rect: Some(egui::Rect::from_min_size(
                                    egui::Pos2::ZERO,
                                    egui::vec2(width, 800.0),
                                )),
                                ..Default::default()
                            },
                            |ui| app.frame_ui(ui),
                        );
                        output.textures_delta.clear();
                    }
                    let rect = |name: &str| {
                        egui::containers::panel::PanelState::load(&ctx, egui::Id::new(name))
                            .expect("the panel was drawn")
                            .outer_rect
                    };
                    let side = rect(&format!("{panel}-panel"));
                    let library = rect("sidebar");
                    let player = rect("player-bar");
                    assert_eq!(side.top(), library.top(), "{panel} at {width} in {theme}");
                    let bar = rect("top-bar");
                    assert_eq!(bar.width(), width, "the bar spans the window");
                    assert_eq!(side.top(), bar.bottom(), "{panel} starts under the bar");
                    assert_eq!(side.bottom(), player.top());
                    let search = ctx.read_response(egui::Id::new("global-search")).unwrap();
                    assert!(search.rect.bottom() <= side.top());
                }
            }
            app.backend.shutdown();
        }
    }

    /// #644: Go to song radio from a list names the radio after the song
    /// even when the song was never played or seen on a radio, instead of
    /// opening a page titled just "Radio" with no cover.
    #[test]
    fn song_radio_from_liked_songs_is_named_after_the_song() {
        let (ctx, mut app) = accessible_app("liked-song-radio");
        let view = crate::ui::collection::liked;
        let song = app
            .library
            .liked
            .items
            .last()
            .expect("a liked song")
            .track
            .clone();
        let seed = song.uri.clone();
        // Only songs that played or came back from a radio are cached.
        app.track_cache.clear();
        view_frame(&ctx, &mut app, vec![], view);
        let text = view_frame(&ctx, &mut app, vec![], view);
        let row = text
            .iter()
            .rev()
            .find(|(text, _)| text == &song.name)
            .unwrap_or_else(|| panic!("{} in Liked Songs", song.name))
            .1
            .center();
        view_frame(
            &ctx,
            &mut app,
            pointer_click(row, egui::PointerButton::Secondary),
            view,
        );
        let text = view_frame(&ctx, &mut app, vec![], view);
        let radio = text
            .iter()
            .find(|(text, _)| text == "Go to song radio")
            .expect("the song's menu")
            .1
            .center();
        app.actions.clear();
        view_frame(
            &ctx,
            &mut app,
            pointer_click(radio, egui::PointerButton::Primary),
            view,
        );
        let actions = std::mem::take(&mut app.actions);
        assert!(
            matches!(actions.as_slice(), [Action::OpenSongRadio { uri, .. }] if uri == &seed),
            "the menu opens the song's radio: {actions:?}"
        );
        assert!(
            app.track_cache.is_empty(),
            "the menu leaves the cache to the action, applied after drawing"
        );
        for action in actions {
            app.apply(action, &ctx);
        }
        assert_eq!(app.page(), &Page::Radio(seed.clone()));
        assert_eq!(
            app.radio_name(&seed),
            Some(format!("{} Radio", song.name)),
            "the radio is named after the song"
        );
        assert_eq!(
            app.radio_pages[&seed].name,
            Some(format!("{} Radio", song.name)),
            "the page keeps the name"
        );
        app.backend.shutdown();
    }

    /// A song already cached from an album's song list, which comes without
    /// the album, takes the row's album for the radio's cover, while what
    /// the cache already knows is kept.
    #[test]
    fn song_radio_takes_the_rows_album_art_for_a_cached_song() {
        let (ctx, mut app) = accessible_app("song-radio-album-art");
        let song = app
            .library
            .liked
            .items
            .last()
            .expect("a liked song")
            .track
            .clone();
        assert!(
            song.album.as_ref().is_some_and(|a| !a.images.is_empty()),
            "the demo's liked song has album art"
        );
        let seed = song.uri.clone();
        let id = crate::util::uri_id(&seed).expect("a track id").to_owned();
        let mut cached = song.clone();
        cached.album = None;
        cached.name = "Cached name".into();
        app.track_cache.clear();
        app.track_cache.insert(id.clone(), cached);
        app.apply(
            Action::OpenSongRadio {
                uri: seed.clone(),
                track: Box::new(song.clone()),
            },
            &ctx,
        );
        assert_eq!(app.page(), &Page::Radio(seed.clone()));
        assert_eq!(
            app.radio_images(&seed),
            song.album.as_ref().unwrap().images,
            "the cover comes from the row's album"
        );
        assert_eq!(
            app.track_cache[&id].name, "Cached name",
            "the cached song is kept"
        );
        app.backend.shutdown();
    }

    /// Discography placeholders fill the old grid, including any space
    /// reserved for pagination, without relying on an outer minimum height.
    #[test]
    fn discography_placeholders_fill_the_previous_grid_height() {
        use crate::ui::widgets;

        let (ctx, mut app) = accessible_app("discography-placeholder-height");
        for light in [false, true] {
            ctx.set_theme(if light {
                egui::Theme::Light
            } else {
                egui::Theme::Dark
            });
            for width in [760.0, 1280.0] {
                for count in [1, 8, 20] {
                    for footer in [0.0, 32.0] {
                        let mut loaded_height = 0.0;
                        let mut output = ctx.run_ui(
                            egui::RawInput {
                                screen_rect: Some(egui::Rect::from_min_size(
                                    egui::Pos2::ZERO,
                                    egui::vec2(width, 6000.0),
                                )),
                                ..Default::default()
                            },
                            |ui| {
                                ui.set_width(width - 298.0);
                                loaded_height = ui
                                    .scope(|ui| {
                                        widgets::grid(ui, |ui| {
                                            for index in 0..count {
                                                let album = super::album(index);
                                                widgets::card(
                                                    ui,
                                                    &mut app,
                                                    None,
                                                    &album.name,
                                                    "2026 • Album",
                                                    widgets::CardCover::square(false),
                                                );
                                            }
                                        });
                                        ui.add_space(footer);
                                    })
                                    .response
                                    .rect
                                    .height();
                            },
                        );
                        output.textures_delta.clear();
                        let palette = app.palette;
                        let locale = app.locale;
                        let mut skeleton_height = 0.0;
                        let mut output = ctx.run_ui(
                            egui::RawInput {
                                screen_rect: Some(egui::Rect::from_min_size(
                                    egui::Pos2::ZERO,
                                    egui::vec2(width, 6000.0),
                                )),
                                ..Default::default()
                            },
                            |ui| {
                                ui.set_width(width - 298.0);
                                skeleton_height = ui
                                    .scope(|ui| {
                                        widgets::grid(ui, |ui| {
                                            widgets::skeleton_cards_filling(
                                                ui,
                                                &palette,
                                                locale,
                                                count,
                                                false,
                                                loaded_height,
                                            );
                                        });
                                    })
                                    .response
                                    .rect
                                    .height();
                            },
                        );
                        output.textures_delta.clear();
                        assert!(
                            (skeleton_height - loaded_height).abs() <= 1.0,
                            "{width}px, light={light}, {count} cards, footer={footer}: \
                             loaded {loaded_height}, skeletons {skeleton_height}"
                        );
                    }
                }
            }
        }
        app.backend.shutdown();
    }

    /// Choosing a discography category for the first time must not move the
    /// page: placeholders replace the old category and reserve its height
    /// until the selected category arrives.
    #[test]
    fn a_discography_category_keeps_the_page_scrolled_while_it_loads() {
        for width in [760.0, 1280.0] {
            for light in [false, true] {
                check_discography_category_scroll(width, light);
            }
        }
    }

    /// Exercises the category change at one window width and theme.
    fn check_discography_category_scroll(width: f32, light: bool) {
        use egui::accesskit::Role;

        let (ctx, mut app) = accessible_app("discography-filter-scroll");
        app.settings.theme = if light {
            crate::settings::ThemeChoice::Light
        } else {
            crate::settings::ThemeChoice::Dark
        };
        // More than six placeholders can fill: preserving the old height
        // must work for a long discography too.
        let releases: Vec<_> = (0..20)
            .map(|index| {
                let mut album = super::album(index);
                album.name = format!("Previous release {index}");
                album
            })
            .collect();
        let mut list = PagedList::default();
        list.absorb(0, super::page(releases));
        app.artist_pages
            .get_mut("art0")
            .unwrap()
            .albums
            .insert(DiscographyFilter::All.groups().to_string(), list);
        let page = Page::Artist("art0".into());
        app.open(page.clone());
        let scrolled_id = egui::Id::new(("page-scrolled", page.encode(), false));
        let singles = DiscographyFilter::Singles.label(app.locale).into_owned();
        let screen = egui::vec2(width, 900.0);
        let mut time = 0.0;
        let mut draw = |app: &mut App, events: Vec<egui::Event>| {
            time += 1.0 / 60.0;
            let mut output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, screen)),
                    time: Some(time),
                    events,
                    ..Default::default()
                },
                |ui| app.frame_ui(ui),
            );
            output.textures_delta.clear();
            let offset = ctx
                .data(|data| data.get_temp::<f32>(scrolled_id))
                .unwrap_or(0.0);
            let tree = output.platform_output.accesskit_update.unwrap();
            (offset, tree)
        };
        for _ in 0..4 {
            draw(&mut app, Vec::new());
        }
        let wheel = |notches: f32| {
            vec![
                egui::Event::PointerMoved(egui::pos2(550.0, 400.0)),
                egui::Event::MouseWheel {
                    unit: egui::MouseWheelUnit::Line,
                    delta: egui::vec2(0.0, -notches),
                    phase: egui::TouchPhase::Move,
                    modifiers: egui::Modifiers::NONE,
                },
            ]
        };
        let chip_bounds = |tree: &egui::accesskit::TreeUpdate| {
            tree.nodes
                .iter()
                .find(|(_, node)| {
                    node.role() == Role::Button && node.label() == Some(singles.as_str())
                })
                .and_then(|(_, node)| node.bounds())
        };
        // egui smooths a wheel notch over a few frames, so let the page come
        // to rest after each one before reading the chip's position.
        macro_rules! settle {
            () => {{
                let mut last = f32::NAN;
                let mut still = 0;
                let mut offset = 0.0;
                for _ in 0..120 {
                    offset = draw(&mut app, Vec::new()).0;
                    if (offset - last).abs() < 0.01 {
                        still += 1;
                    } else {
                        still = 0;
                    }
                    last = offset;
                    if still >= 3 {
                        break;
                    }
                }
                offset
            }};
        }
        let mut at = None;
        let mut before = 0.0;
        let mut direction = 1.0;
        for _ in 0..20 {
            let (offset, tree) = draw(&mut app, Vec::new());
            let Some(bounds) = chip_bounds(&tree) else {
                draw(&mut app, wheel(direction));
                settle!();
                continue;
            };
            // In view: under pane 1's row, where the page starts, and well
            // above its foot.
            let top = app
                .pane_rects
                .iter()
                .find(|(pane, _)| *pane == crate::model::Pane::Middle)
                .map_or(60.0, |(_, rect)| f64::from(rect.top()));
            if bounds.y0 >= top && bounds.y1 <= top + 140.0 {
                before = offset;
                at = Some(egui::pos2(
                    ((bounds.x0 + bounds.x1) / 2.0) as f32,
                    ((bounds.y0 + bounds.y1) / 2.0) as f32,
                ));
                break;
            }
            direction = if bounds.y0 < top { -1.0 } else { 1.0 };
            draw(&mut app, wheel(direction));
            settle!();
        }
        let at = at.unwrap_or_else(|| panic!("no visible {singles:?} chip"));
        draw(
            &mut app,
            vec![
                egui::Event::PointerMoved(at),
                egui::Event::PointerButton {
                    pos: at,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: egui::Modifiers::NONE,
                },
                egui::Event::PointerButton {
                    pos: at,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
        let after = settle!();
        assert_eq!(
            app.artist_pages["art0"].filter,
            DiscographyFilter::Singles,
            "the click must select the chip"
        );
        assert!(
            (after - before).abs() <= 1.0,
            "selecting {singles:?} moved the page from {before} to {after}"
        );

        let (_, tree) = draw(&mut app, Vec::new());
        let loading = crate::i18n::gettext(app.locale, "Loading…");
        assert!(
            tree.nodes.iter().any(|(_, node)| {
                node.label() == Some(loading.as_ref()) || node.value() == Some(loading.as_ref())
            }),
            "the selected category shows loading placeholders"
        );
        assert!(
            tree.nodes.iter().all(|(_, node)| {
                !node
                    .label()
                    .is_some_and(|label| label.starts_with("Previous release "))
            }),
            "the previous category's cards must disappear while loading"
        );

        // The answer arrives with as many cards as the list it replaces, so
        // taking its place must leave the reader where they were.
        let mut list = PagedList::default();
        list.absorb(
            0,
            super::page(
                (0..20)
                    .map(|index| {
                        let mut album = super::album(index);
                        album.name = format!("Selected single {index}");
                        album.album_type = Some("single".into());
                        album
                    })
                    .collect(),
            ),
        );
        app.artist_pages
            .get_mut("art0")
            .unwrap()
            .albums
            .insert(DiscographyFilter::Singles.groups().to_string(), list);
        let loaded = settle!();
        assert_eq!(
            app.artist_pages["art0"].filter,
            DiscographyFilter::Singles,
            "the loaded category remains selected"
        );
        assert!(
            (loaded - before).abs() <= 1.0,
            "loading {singles:?} moved the page from {before} to {loaded}"
        );
        let (_, tree) = draw(&mut app, Vec::new());
        assert!(
            tree.nodes.iter().any(|(_, node)| {
                node.label()
                    .is_some_and(|label| label.starts_with("Selected single "))
            }),
            "the selected category replaces the placeholders"
        );
        app.backend.shutdown();
    }

    /// The sidebar map's choices, where they stand: the lowest "Zoom in"
    /// in the left pane.
    fn sidebar_map_choices_y(ctx: &egui::Context, app: &mut App, time: f64, height: f32) -> f64 {
        let mut output = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(1280.0, height),
                )),
                time: Some(time),
                predicted_dt: 1.0 / 60.0,
                ..Default::default()
            },
            |ui| app.frame_ui(ui),
        );
        output.textures_delta.clear();
        let tree = output.platform_output.accesskit_update.expect("tree");
        tree.nodes
            .iter()
            .filter(|(_, node)| node.label() == Some("Zoom in"))
            .filter_map(|(_, node)| node.bounds())
            .filter(|bounds| bounds.x1 < 420.0)
            .map(|bounds| bounds.y0)
            .fold(f64::MIN, f64::max)
    }

    /// A song heard whole before shows whole from the start when it plays
    /// again, as after the app is opened anew, before any of it is heard
    /// this time; and stays whole as it plays and after a seek.
    #[test]
    fn a_song_heard_before_shows_its_whole_waveform_from_the_start() {
        use crate::waveform::{Bin, Mark, Wave};
        let (ctx, mut app) = accessible_app("waveform-kept");
        let now = app.now_playing().expect("the demo plays a song");
        let mut kept = Wave::new(&now.uri, now.duration_ms).expect("a wave");
        for (index, bin) in kept.bins.iter_mut().enumerate() {
            *bin = Bin {
                peak: 40 + (index % 200) as u8,
                low: 90,
                mid: 60,
                high: 30,
            };
        }
        let bins = kept.bins.len();
        crate::waveform::store(&app.dirs.waveform_cache_dir(), &kept, None).expect("kept");

        app.settings.waveform_seek = true;
        let mut whole = false;
        for _ in 0..400 {
            // The app's own work between frames: what the player and the
            // disk send back.
            app.background_frame(&ctx);
            accessible_frame(&ctx, &mut app, vec![]);
            if app
                .seek_wave(&now.uri)
                .is_some_and(|wave| wave.heard() == bins)
            {
                whole = true;
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        assert!(whole, "read back whole before any of it is heard");
        assert_eq!(*app.seek_wave(&now.uri).unwrap(), kept);

        // Heard from the start this time: what is heard now takes its
        // place, the rest still from before.
        let recorder = &app.winamp.tap.wave;
        recorder.mark(Mark::Track {
            uri: now.uri.clone(),
            duration_ms: now.duration_ms,
        });
        recorder.mark(Mark::At { position_ms: 0 });
        recorder.record(&vec![0.5; 44_100 * 2], 1.0);
        app.background_frame(&ctx);
        accessible_frame(&ctx, &mut app, vec![]);
        let wave = app.seek_wave(&now.uri).expect("a wave");
        assert_eq!(wave.heard(), bins, "whole as it plays");
        assert_ne!(*wave, kept, "what is heard now shows");
        assert_eq!(wave.bins[bins - 1], kept.bins[bins - 1]);

        // A seek past the middle: still whole, the bins there now heard.
        let recorder = &app.winamp.tap.wave;
        recorder.mark(Mark::At {
            position_ms: now.duration_ms / 2,
        });
        recorder.record(&vec![0.25; 44_100 * 2], 1.0);
        app.background_frame(&ctx);
        accessible_frame(&ctx, &mut app, vec![]);
        let wave = app.seek_wave(&now.uri).expect("a wave");
        assert_eq!(wave.heard(), bins, "whole after a seek");

        // Played again at once, as on repeat or a skip back, before its copy
        // on disk is written: still whole, from what was just heard.
        let _ = std::fs::remove_file(crate::waveform::file(
            &app.dirs.waveform_cache_dir(),
            &now.uri,
        ));
        let heard = app.seek_wave(&now.uri).expect("a wave");
        let recorder = &app.winamp.tap.wave;
        recorder.mark(Mark::Track {
            uri: now.uri.clone(),
            duration_ms: now.duration_ms,
        });
        app.background_frame(&ctx);
        accessible_frame(&ctx, &mut app, vec![]);
        let wave = app.seek_wave(&now.uri).expect("a wave");
        assert_eq!(wave.heard(), bins, "whole when played again");
        // The same, but for the last bin heard, closed when the song ended.
        let changed = wave
            .bins
            .iter()
            .zip(&heard.bins)
            .filter(|(a, b)| a != b)
            .count();
        assert!(changed <= 1, "{changed} bins changed");
        app.backend.shutdown();
    }

    #[test]
    fn sidebar_map_choices_settle_at_once_when_the_cover_folds() {
        // They used to creep two points a frame to their place, seconds
        // of sliding, after the cover under them folded away.
        for height in [600.0, 800.0, 1080.0] {
            let (ctx, mut app) = accessible_app("map-choices-settle");
            app.settings.sidebar_map = true;
            app.settings.home.both_maps = true;
            app.settings.art_expanded = true;
            let mut time = 0.0;
            let mut frame = |app: &mut App| {
                time += 1.0 / 60.0;
                sidebar_map_choices_y(&ctx, app, time, height)
            };
            for _ in 0..20 {
                frame(&mut app);
            }
            let over_cover = frame(&mut app);
            assert!(over_cover > 0.0, "the map's choices show at {height}");

            app.settings.art_expanded = false;
            let folded: Vec<f64> = (0..8).map(|_| frame(&mut app)).collect();
            assert!(
                folded[0] > over_cover + 24.0,
                "at {height} the choices move down with the cover gone: {over_cover} then {folded:?}"
            );
            assert!(
                folded.iter().all(|y| (y - folded[0]).abs() < 0.5),
                "at {height} the choices are in place in the first frame: {folded:?}"
            );

            app.settings.art_expanded = true;
            let opened: Vec<f64> = (0..8).map(|_| frame(&mut app)).collect();
            assert!(
                opened.iter().all(|y| (y - over_cover).abs() < 0.5),
                "at {height} the choices go back above the cover at once: {opened:?}"
            );
            app.backend.shutdown();
        }
    }
}
