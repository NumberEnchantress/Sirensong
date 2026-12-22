//! The phone's media controls: the notification, the lock screen and
//! headset buttons.
//!
//! `PlaybackService.java` holds Android's `MediaSession` and the media
//! notification. [`Media::sync`] tells it what this phone plays, from
//! [`App::now_playing_shown`], whenever that changes; it reports the
//! buttons pressed there through [`nativeCommand`], and [`take_commands`]
//! hands them to the app as the player bar's own actions.
//!
//! Only this phone's own playback has a notification: it starts with the
//! first song played here and ends when playback moves to another device
//! or stops. Nothing here logs what is playing.
//!
//! [`nativeCommand`]: Java_io_github_numberenchantress_sirensong_PlaybackService_nativeCommand

use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard};
use std::time::Instant;

use eframe::egui;
use jni::JNIEnv;
use jni::objects::{JClass, JObject, JValue};
use jni::sys::{jint, jlong};
use spotifast::app::{App, NowPlaying};
use spotifast::model::Action;

/// A button pressed on the notification, the lock screen or a headset.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Command {
    Play,
    Pause,
    PlayPause,
    Next,
    Previous,
    /// Seek to this many milliseconds into the song.
    Seek(u32),
}

/// Commands waiting for the next frame or background tick.
static COMMANDS: Mutex<Vec<Command>> = Mutex::new(Vec::new());

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// `PlaybackService.nativeCommand(code, argument)`, on Android's UI thread.
///
/// `code` 1 plays, 2 pauses, 3 toggles, 4 skips to the next song, 5 to the
/// previous one, 6 seeks to `argument` milliseconds.
#[unsafe(no_mangle)]
pub extern "system" fn Java_io_github_numberenchantress_sirensong_PlaybackService_nativeCommand(
    _env: JNIEnv,
    _class: JClass,
    code: jint,
    argument: jlong,
) {
    let command = match code {
        1 => Command::Play,
        2 => Command::Pause,
        3 => Command::PlayPause,
        4 => Command::Next,
        5 => Command::Previous,
        6 => Command::Seek(u32::try_from(argument.max(0)).unwrap_or(u32::MAX)),
        _ => return,
    };
    log::info!("media control: {command:?}");
    lock(&COMMANDS).push(command);
    crate::background::wake();
}

/// Turns the buttons pressed since the last frame into the player bar's
/// actions, as the desktop's media controls do. Returns whether one was a
/// seek.
pub fn take_commands(app: &mut App) -> bool {
    let commands = std::mem::take(&mut *lock(&COMMANDS));
    let seeks = commands
        .iter()
        .any(|command| matches!(command, Command::Seek(_)));
    if commands.is_empty() {
        return false;
    }
    let mut playing = app.now_playing().is_some_and(|now| now.playing);
    for command in commands {
        let action = match command {
            Command::Play => (!playing).then_some(Action::TogglePlay),
            Command::Pause => playing.then_some(Action::TogglePlay),
            Command::PlayPause => Some(Action::TogglePlay),
            Command::Next => Some(Action::Next),
            Command::Previous => Some(Action::Previous),
            Command::Seek(position_ms) => Some(Action::Seek(position_ms)),
        };
        if matches!(action, Some(Action::TogglePlay)) {
            playing = !playing;
        }
        if let Some(action) = action {
            app.actions.push(action);
        }
    }
    seeks
}

/// The song as the notification shows it.
#[derive(Clone, Debug, PartialEq)]
struct Song {
    title: String,
    artist: String,
    album: String,
    duration_ms: u32,
    /// The cover's file in the art cache, once it is there.
    art: Option<PathBuf>,
}

/// What `PlaybackService` was last told.
struct Sent {
    song: Song,
    playing: bool,
    position_ms: u32,
    at: Instant,
}

/// How far the position may stray from where the notification's own clock
/// puts it before it is told again: a seek, or a stall.
const POSITION_SLACK_MS: u64 = 1_500;

/// Keeps `PlaybackService` up to date with this phone's playback.
#[derive(Default)]
pub struct Media {
    sent: Option<Sent>,
    /// Tell the service the position once, however little it moved.
    moved: bool,
}

impl Media {
    /// The media controls sought: they show where the app puts the song, even
    /// within [`POSITION_SLACK_MS`] of where they had it.
    pub fn sought(&mut self) {
        self.moved = true;
    }

    /// After each frame or background tick: tells the service when the
    /// song, play or pause, or the position (a seek) changed.
    pub fn sync(&mut self, app: &App, ctx: &egui::Context) {
        // The remembered song from the last run is shown paused until it is
        // played; it is not playing here yet.
        let now = app
            .now_playing_shown()
            .filter(|now| now.local && !now.resuming);
        let Some(now) = now else {
            if self.sent.take().is_some() {
                log::info!("playback left this phone: ending the media notification");
                stop();
            }
            return;
        };
        // The notification starts with playback, not with a paused song.
        if self.sent.is_none() && !now.playing {
            return;
        }
        let song = Song {
            title: now.title.clone(),
            artist: now.subtitle.clone(),
            album: now.album_name.clone(),
            duration_ms: now.duration_ms,
            art: art_file(app, ctx, &now),
        };
        let moved = std::mem::take(&mut self.moved);
        let due = self.sent.as_ref().is_none_or(|sent| {
            moved
                || sent.song != song
                || sent.playing != now.playing
                || strayed(sent, now.position_ms)
        });
        if !due {
            return;
        }
        if self.sent.is_none() {
            log::info!("playing on this phone: starting the media notification");
        }
        update(&song, now.playing, now.position_ms);
        self.sent = Some(Sent {
            song,
            playing: now.playing,
            position_ms: now.position_ms,
            at: Instant::now(),
        });
    }

    /// Whether this phone plays a song now, as last told to the service.
    #[cfg(feature = "demo")]
    pub fn playing(&self) -> bool {
        self.sent.as_ref().is_some_and(|sent| sent.playing)
    }
}

/// Whether `position_ms` is not where the notification's clock has got to.
fn strayed(sent: &Sent, position_ms: u32) -> bool {
    let expected = if sent.playing {
        u64::from(sent.position_ms) + sent.at.elapsed().as_millis() as u64
    } else {
        u64::from(sent.position_ms)
    };
    u64::from(position_ms).abs_diff(expected) > POSITION_SLACK_MS
}

/// The cover's file for the notification and the lock screen: the large
/// one, which the player bar does not download, so it is fetched here,
/// the one request the media controls add. Unlike the desktop's, on metered
/// connections too: telling needs a permission the app does not ask for.
fn art_file(app: &App, ctx: &egui::Context, now: &NowPlaying) -> Option<PathBuf> {
    let art = app.backend.art();
    if let Some(url) = &now.art_url {
        if let Some(file) = art.cached_file(url) {
            return Some(file);
        }
        art.prefetch(ctx, url);
    }
    now.art_small
        .as_deref()
        .and_then(|url| art.cached_file(url))
}

/// `MainActivity.updatePlayback`.
fn update(song: &Song, playing: bool, position_ms: u32) {
    let result = crate::bridge::with_env(|env| {
        let title = JObject::from(env.new_string(&song.title)?);
        let artist = JObject::from(env.new_string(&song.artist)?);
        let album = JObject::from(env.new_string(&song.album)?);
        let art = match &song.art {
            Some(file) => JObject::from(env.new_string(file.to_string_lossy())?),
            None => JObject::null(),
        };
        call_update(
            env,
            &[
                JValue::Bool(1),
                JValue::Bool(playing.into()),
                JValue::Object(&title),
                JValue::Object(&artist),
                JValue::Object(&album),
                JValue::Long(i64::from(song.duration_ms)),
                JValue::Long(i64::from(position_ms)),
                JValue::Object(&art),
            ],
        )
    });
    if let Err(error) = result {
        log::warn!("unable to update the media notification: {error}");
    }
}

/// `MainActivity.updatePlayback` with nothing playing here.
fn stop() {
    let none = JObject::null();
    let result = crate::bridge::with_env(|env| {
        call_update(
            env,
            &[
                JValue::Bool(0),
                JValue::Bool(0),
                JValue::Object(&none),
                JValue::Object(&none),
                JValue::Object(&none),
                JValue::Long(0),
                JValue::Long(0),
                JValue::Object(&none),
            ],
        )
    });
    if let Err(error) = result {
        log::warn!("unable to end the media notification: {error}");
    }
}

fn call_update(env: &mut JNIEnv, arguments: &[JValue]) -> jni::errors::Result<()> {
    crate::bridge::call_main_activity(
        env,
        "updatePlayback",
        "(ZZLjava/lang/String;Ljava/lang/String;Ljava/lang/String;JJLjava/lang/String;)V",
        arguments,
    )
}
