//! The sleep timer: after a while, or at the end of the song playing,
//! the music fades out and pauses. Kept only while the app runs.
//!
//! This is the timer's arithmetic alone; the app feeds it the clock and
//! the song playing, and does what [`Step`] says.

use std::time::{Duration, Instant};

/// How long the music takes to fade out before it pauses.
pub const FADE: Duration = Duration::from_secs(10);

/// The times the menu offers, in minutes.
pub const MINUTES: [u32; 4] = [15, 30, 45, 60];

/// How often a fade sets a remote device's volume: each is a request to
/// Spotify.
pub const REMOTE_STEP: Duration = Duration::from_secs(1);

/// When the timer ends.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Until {
    /// At this moment.
    At(Instant),
    /// When the song with this URI stops being the one playing: it ended,
    /// or something else started.
    SongEnds(String),
}

/// What the app does at this moment.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Step {
    /// Nothing: no timer, or not its time yet.
    Wait,
    /// Play at this share of the volume, from 1 down to 0.
    Fade(f32),
    /// Pause now; the timer is over.
    Pause,
}

/// The sleep timer.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SleepTimer {
    until: Option<Until>,
}

impl SleepTimer {
    /// Ends after `minutes`, counted from `now`.
    pub fn set_minutes(&mut self, now: Instant, minutes: u32) {
        self.until = Some(Until::At(
            now + Duration::from_secs(u64::from(minutes) * 60),
        ));
    }

    /// Ends when the song with `uri` does. Without a song playing there is
    /// nothing to wait for, and the timer is off.
    pub fn set_end_of_song(&mut self, uri: Option<String>) {
        self.until = uri.map(Until::SongEnds);
    }

    pub fn clear(&mut self) {
        self.until = None;
    }

    pub fn until(&self) -> Option<&Until> {
        self.until.as_ref()
    }

    pub fn is_set(&self) -> bool {
        self.until.is_some()
    }

    /// Whole minutes left, rounded up, for a timer set to a time.
    pub fn minutes_left(&self, now: Instant) -> Option<u32> {
        match &self.until {
            Some(Until::At(at)) => Some(
                u32::try_from(at.saturating_duration_since(now).as_secs().div_ceil(60))
                    .unwrap_or(u32::MAX),
            ),
            _ => None,
        }
    }

    /// What to do at `now`, with `playing` the URI of the song playing (or
    /// paused) and `left` how much of it remains. Ending the timer clears
    /// it, so `Pause` comes once.
    pub fn step(&mut self, now: Instant, playing: Option<&str>, left: Option<Duration>) -> Step {
        let step = match &self.until {
            None => Step::Wait,
            Some(Until::At(at)) => fade_before(at.saturating_duration_since(now)),
            Some(Until::SongEnds(uri)) => {
                if playing != Some(uri.as_str()) {
                    Step::Pause
                } else {
                    left.map_or(Step::Wait, fade_before)
                }
            }
        };
        if step == Step::Pause {
            self.until = None;
        }
        step
    }
}

/// A fade under way: the volume it started from, which comes back after
/// the pause, and the last volume it set.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Fade {
    pub from: u8,
    sent: Option<(u8, Instant)>,
}

impl Fade {
    pub fn starting_at(volume: u8) -> Self {
        Self {
            from: volume,
            sent: None,
        }
    }

    /// The volume to set at `now` for `share` of the start, or `None` when
    /// it is already set or, for a `remote` device, set too lately.
    pub fn next(&mut self, now: Instant, share: f32, remote: bool) -> Option<u8> {
        let target = (f32::from(self.from) * share.clamp(0.0, 1.0)).round() as u8;
        let due = match self.sent {
            None => true,
            Some((sent, at)) => {
                sent != target && (!remote || now.saturating_duration_since(at) >= REMOTE_STEP)
            }
        };
        due.then(|| {
            self.sent = Some((target, now));
            target
        })
    }
}

/// The step with `left` until the end.
fn fade_before(left: Duration) -> Step {
    if left.is_zero() {
        Step::Pause
    } else if left < FADE {
        Step::Fade(left.as_secs_f32() / FADE.as_secs_f32())
    } else {
        Step::Wait
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SONG: &str = "spotify:track:4uLU6hMCjMI75M1A2tKUQC";
    const NEXT: &str = "spotify:track:0VjIjW4GlUZAMYd2vXMi3b";

    #[test]
    fn a_timer_set_to_a_time_waits_fades_then_pauses_once() {
        let start = Instant::now();
        let mut timer = SleepTimer::default();
        timer.set_minutes(start, 15);
        assert_eq!(timer.minutes_left(start), Some(15));
        assert_eq!(
            timer.minutes_left(start + Duration::from_secs(61)),
            Some(14)
        );
        let end = start + Duration::from_secs(15 * 60);
        assert_eq!(
            timer.step(end - Duration::from_secs(11), Some(SONG), None),
            Step::Wait
        );
        match timer.step(end - Duration::from_secs(5), Some(SONG), None) {
            Step::Fade(share) => assert!((share - 0.5).abs() < 1e-3, "{share}"),
            other => panic!("halfway through the fade: {other:?}"),
        }
        assert_eq!(timer.step(end, Some(SONG), None), Step::Pause);
        assert!(!timer.is_set(), "the timer is over");
        assert_eq!(
            timer.step(end + Duration::from_secs(1), Some(SONG), None),
            Step::Wait
        );
    }

    #[test]
    fn a_timer_found_late_pauses_at_once() {
        let start = Instant::now();
        let mut timer = SleepTimer::default();
        timer.set_minutes(start, 30);
        let late = start + Duration::from_secs(2 * 3600);
        assert_eq!(timer.step(late, None, None), Step::Pause);
    }

    #[test]
    fn the_end_of_a_song_fades_its_last_seconds_and_pauses_on_the_next() {
        let now = Instant::now();
        let mut timer = SleepTimer::default();
        timer.set_end_of_song(Some(SONG.to_string()));
        assert_eq!(
            timer.step(now, Some(SONG), Some(Duration::from_secs(90))),
            Step::Wait
        );
        assert!(matches!(
            timer.step(now, Some(SONG), Some(Duration::from_secs(2))),
            Step::Fade(_)
        ));
        assert_eq!(
            timer.step(now, Some(NEXT), Some(Duration::from_secs(200))),
            Step::Pause
        );
        assert!(!timer.is_set());
    }

    #[test]
    fn the_end_of_a_song_is_also_something_else_starting_or_nothing_playing() {
        let now = Instant::now();
        let mut timer = SleepTimer::default();
        timer.set_end_of_song(Some(SONG.to_string()));
        assert_eq!(timer.step(now, None, None), Step::Pause);
    }

    #[test]
    fn without_a_song_the_end_of_the_song_is_no_timer() {
        let mut timer = SleepTimer::default();
        timer.set_end_of_song(None);
        assert!(!timer.is_set());
        assert_eq!(timer.minutes_left(Instant::now()), None);
    }

    #[test]
    fn a_fade_follows_every_step_here_and_one_a_second_on_a_remote_device() {
        let start = Instant::now();
        let mut here = Fade::starting_at(80);
        assert_eq!(here.next(start, 1.0, false), Some(80));
        assert_eq!(here.next(start, 1.0, false), None, "already set");
        assert_eq!(here.next(start, 0.5, false), Some(40));
        let mut remote = Fade::starting_at(80);
        assert_eq!(remote.next(start, 0.9, true), Some(72));
        assert_eq!(
            remote.next(start + Duration::from_millis(400), 0.8, true),
            None
        );
        assert_eq!(
            remote.next(start + Duration::from_secs(1), 0.7, true),
            Some(56)
        );
        assert_eq!(remote.from, 80, "the volume to put back");
    }

    #[test]
    fn off_is_off() {
        let now = Instant::now();
        let mut timer = SleepTimer::default();
        timer.set_minutes(now, 45);
        timer.clear();
        assert_eq!(
            timer.step(now + Duration::from_secs(3600), Some(SONG), None),
            Step::Wait
        );
    }
}
