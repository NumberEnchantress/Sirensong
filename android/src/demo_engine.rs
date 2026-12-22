//! The demo build's stand-in for librespot: plays the demo playlist's
//! songs on this phone, so the media notification, the lock screen and
//! their buttons can be tried without an account. The demo has no Spotify
//! session, and the app's own player commands go nowhere without one.
//!
//! The displayed song becomes this phone's playback, paused. Play, Pause,
//! Next, Previous and Seek, from the player bar or the media controls,
//! move it here instead of in an engine; [`crate::tone`] makes the sound.
//! Demo builds only.

use std::time::Instant;

use spotifast::api::models::{Image, PlayableItem, Track};
use spotifast::app::App;
use spotifast::model::Action;
use spotifast::player::{LocalTrack, Playback};

/// The demo playlist the songs come from.
const PLAYLIST: &str = "pl1";

/// Makes the displayed demo song this phone's playback, paused.
pub fn start(app: &mut App) {
    let Some(now) = app.now_playing() else {
        return;
    };
    app.local_ready = true;
    app.local.track = Some(LocalTrack {
        uri: now.uri,
        title: now.title,
        artists: now.artists,
        album: now.album_name,
        art_url: now.art_url,
        art_small_url: now.art_small,
        duration_ms: now.duration_ms,
        is_episode: now.is_episode,
    });
    app.local.volume = app.settings.volume;
    app.local.position_ms = now.position_ms;
    app.local.position_at = None;
    app.local.playback = Playback::Paused;
}

/// Follows the app's own Play and Pause, which the player bar carries out
/// while drawing.
#[derive(Default)]
pub struct Engine {
    /// Whether the app showed the song playing at the last frame.
    shown: bool,
}

impl Engine {
    /// Before each frame or tick: carries out the player actions the app
    /// was given (the media controls' among them), takes up a Play or
    /// Pause the app showed since the last frame, and moves on at the end
    /// of a song.
    pub fn run(&mut self, app: &mut App) {
        // The player bar plays and pauses through the app's own engine
        // commands, which go nowhere here, and shows the change for a few
        // seconds: a change it shows is taken up as a real engine would.
        let shown = app.now_playing().is_some_and(|now| now.playing);
        let playing = app.local.playback == Playback::Playing;
        if shown != self.shown && shown != playing {
            set_playing(app, shown);
        }
        let mut actions = std::mem::take(&mut app.actions);
        actions.retain(|action| match action {
            Action::TogglePlay => {
                let playing = app.local.playback == Playback::Playing;
                set_playing(app, !playing);
                false
            }
            Action::Next => {
                step(app, 1);
                false
            }
            Action::Previous => {
                step(app, -1);
                false
            }
            Action::Seek(position_ms) => {
                app.local.position_ms = *position_ms;
                if app.local.playback == Playback::Playing {
                    app.local.position_at = Some(Instant::now());
                }
                false
            }
            _ => true,
        });
        actions.append(&mut app.actions);
        app.actions = actions;
        let ended = app
            .local
            .track
            .as_ref()
            .is_some_and(|track| app.local.position_now() >= track.duration_ms);
        if ended && app.local.playback == Playback::Playing {
            step(app, 1);
        }
        self.shown = app.now_playing().is_some_and(|now| now.playing);
    }
}

fn set_playing(app: &mut App, playing: bool) {
    app.local.position_ms = app.local.position_now();
    if playing {
        app.local.playback = Playback::Playing;
        app.local.position_at = Some(Instant::now());
    } else {
        app.local.playback = Playback::Paused;
        app.local.position_at = None;
    }
}

/// The next (`by` 1) or previous (`by` -1) song of the demo playlist.
fn step(app: &mut App, by: isize) {
    let tracks: Vec<Track> = app
        .playlist_pages
        .get(PLAYLIST)
        .map(|page| {
            page.items
                .items
                .iter()
                .filter_map(|item| match &item.item {
                    Some(PlayableItem::Track(track)) => Some(track.clone()),
                    _ => None,
                })
                .collect()
        })
        .unwrap_or_default();
    if tracks.is_empty() {
        return;
    }
    let current = app.local.track.as_ref().map(|track| track.uri.clone());
    let index = current
        .and_then(|uri| tracks.iter().position(|track| track.uri == uri))
        .map_or(0, |index| {
            (index as isize + by).rem_euclid(tracks.len() as isize) as usize
        });
    let track = &tracks[index];
    let images = track
        .album
        .as_ref()
        .map(|album| album.images.as_slice())
        .unwrap_or_default();
    app.local.track = Some(LocalTrack {
        uri: track.uri.clone(),
        title: track.name.clone(),
        artists: track.artists.clone(),
        album: track
            .album
            .as_ref()
            .map(|album| album.name.clone())
            .unwrap_or_default(),
        art_url: largest(images),
        art_small_url: images.last().map(|image| image.url.clone()),
        duration_ms: track.duration_ms,
        is_episode: false,
    });
    app.local.track_sequence += 1;
    app.local.position_ms = 0;
    if app.local.playback == Playback::Playing {
        app.local.position_at = Some(Instant::now());
    }
}

fn largest(images: &[Image]) -> Option<String> {
    images
        .iter()
        .max_by_key(|image| image.width.unwrap_or(0))
        .map(|image| image.url.clone())
}
