//! The device's power, session and network state, and what the app may
//! spend because of it.
//!
//! fastframe-power reads the system: energy saver, battery, display, lock,
//! the network's reach and cost, sleep and wake. The app reads its
//! [`Conditions`] and [`Event`]s in the logic pass, which runs with or
//! without a window, and turns the conditions into a [`Budget`] for its
//! drawing and polling here.

pub use fastframe_power::{Ack, Activity, Conditions, Event, KeepAwake, Power};

use crate::player::{LocalState, Playback};

/// How much the app may spend on drawing and polling.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Budget {
    /// As designed.
    #[default]
    Normal,
    /// The user asked to save energy, or the window is not in focus:
    /// animations run at half rate.
    Saver,
    /// Nobody can see the window (none shown, the display off or the session
    /// locked): nothing is drawn and polling slows down.
    Background,
}

/// The budget for `conditions`, given whether a window is shown and focused.
pub fn budget(conditions: Conditions, window_shown: bool, focused: bool) -> Budget {
    if !window_shown || conditions.display_off || conditions.locked {
        Budget::Background
    } else if conditions.saver || !focused {
        Budget::Saver
    } else {
        Budget::Normal
    }
}

/// MilkDrop's frame rate within `conditions`, from the user's `fps` (0 is
/// unlimited): at most 30 while saving energy, and one a second while
/// nobody can see any window (the display off or the session locked).
/// MilkDrop has a window of its own, so the main window's state does not
/// count; its own window being covered or minimised is MilkDrop's to notice.
pub fn milkdrop_fps(conditions: Conditions, fps: u32) -> u32 {
    if conditions.display_off || conditions.locked {
        1
    } else if conditions.saver && (fps == 0 || fps > 30) {
        30
    } else {
        fps
    }
}

/// The frame rate of the main window's visualizers (the player bar's and
/// the mini player's) within `budget`, from the user's `fps` (0 is uncapped,
/// the display's own rate): as chosen in focus, half of it out of focus or
/// while saving energy, and at most 30 while saving energy. `None` while
/// nobody can see the window: no frames. Uncapped halves to 30, the half
/// rate these visualizers always had.
pub fn visualiser_fps(budget: Budget, conditions: Conditions, fps: u32) -> Option<u32> {
    match budget {
        Budget::Background => None,
        Budget::Normal => Some(fps),
        Budget::Saver => {
            let half = if fps == 0 { 30 } else { (fps / 2).max(1) };
            Some(if conditions.saver { half.min(30) } else { half })
        }
    }
}

/// Whether local playback is doing work the user is waiting for, which
/// macOS must not slow down with App Nap while another app is in front,
/// and during which the computer must not go to sleep on its own (#962):
/// playing or loading, including a song playing on through a dropped
/// session while the next one connects (#268). Pause, stop and an output
/// error let the app nap again; remote playback never holds it awake.
pub fn playback_needs_activity(local: &LocalState) -> bool {
    local.error.is_none()
        && (local.loading || matches!(local.playback, Playback::Playing | Playback::Loading))
}

/// How far back [`FrameClock::per_second`] counts.
const FRAME_WINDOW: std::time::Duration = std::time::Duration::from_secs(3);

/// Counts the window's drawn frames, for the `frame-rate` control verb.
#[derive(Debug, Default)]
pub struct FrameClock {
    frames: std::collections::VecDeque<std::time::Instant>,
}

impl FrameClock {
    /// Notes a frame drawn at `now`.
    pub fn tick(&mut self, now: std::time::Instant) {
        self.frames.push_back(now);
        self.forget_before(now);
    }

    /// Frames a second over the last [`FRAME_WINDOW`] up to `now`, or 0
    /// with fewer than two frames in it.
    pub fn per_second(&mut self, now: std::time::Instant) -> f32 {
        self.forget_before(now);
        match (self.frames.front(), self.frames.back()) {
            (Some(first), Some(last)) if self.frames.len() > 1 => {
                let span = last.duration_since(*first).as_secs_f32();
                if span > 0.0 {
                    (self.frames.len() - 1) as f32 / span
                } else {
                    0.0
                }
            }
            _ => 0.0,
        }
    }

    fn forget_before(&mut self, now: std::time::Instant) {
        while self
            .frames
            .front()
            .is_some_and(|first| now.duration_since(*first) > FRAME_WINDOW)
        {
            self.frames.pop_front();
        }
    }
}

/// The most calls [`RepaintWhy`] keeps: a few seconds of a busy window.
const WHY_KEPT: usize = 4096;

/// Which calls asked for the window's frames lately, for the `frame-rate`
/// control verb. egui notes every call, whatever delay it asked for, so a
/// list row asking once a second is noted on each frame it is drawn: the
/// places are counted once a frame, the four seen on most frames are
/// named, and the frames that asked for the next one at once are counted
/// apart. What keeps a window drawing that should be still is among them.
/// Source places only, never what was on screen.
#[derive(Default)]
pub struct RepaintWhy {
    asked: std::collections::VecDeque<(std::time::Instant, &'static str, u32)>,
    frames: std::collections::VecDeque<(std::time::Instant, bool)>,
    summary: Option<(std::time::Instant, String)>,
}

impl RepaintWhy {
    /// Notes the calls that asked for the frame drawn at `now`, once each,
    /// and whether that frame asked for the next one at once.
    pub fn note(&mut self, now: std::time::Instant, causes: &[egui::RepaintCause], at_once: bool) {
        let mut places: Vec<(&'static str, u32)> =
            causes.iter().map(|cause| (cause.file, cause.line)).collect();
        places.sort_unstable();
        places.dedup();
        for (file, line) in places {
            if self.asked.len() == WHY_KEPT {
                self.asked.pop_front();
            }
            self.asked.push_back((now, file, line));
        }
        if self.frames.len() == WHY_KEPT {
            self.frames.pop_front();
        }
        self.frames.push_back((now, at_once));
        let old = |at: &std::time::Instant| now.duration_since(*at) > FRAME_WINDOW;
        while self.asked.front().is_some_and(|(at, ..)| old(at)) {
            self.asked.pop_front();
        }
        while self.frames.front().is_some_and(|(at, _)| old(at)) {
            self.frames.pop_front();
        }
    }

    /// The calls seen on most frames lately, as `file:line xN` joined by
    /// commas, with `N of M frames asked at once`, or `-` when none asked.
    /// Counted again at most once a second.
    pub fn most(&mut self, now: std::time::Instant) -> &str {
        let fresh = self
            .summary
            .as_ref()
            .is_some_and(|(at, _)| now.duration_since(*at) < std::time::Duration::from_secs(1));
        if !fresh {
            let mut counts = std::collections::HashMap::<(&str, u32), usize>::new();
            for (_, file, line) in &self.asked {
                *counts.entry((*file, *line)).or_default() += 1;
            }
            let mut counts: Vec<_> = counts.into_iter().collect();
            counts.sort_by_key(|&(place, count)| (std::cmp::Reverse(count), place));
            let most = if counts.is_empty() {
                "-".to_owned()
            } else {
                let places: Vec<String> = counts
                    .iter()
                    .take(4)
                    .map(|((file, line), count)| format!("{}:{line} x{count}", short_source(file)))
                    .collect();
                let at_once = self.frames.iter().filter(|(_, at_once)| *at_once).count();
                format!(
                    "{}; {at_once} of {} frames asked at once",
                    places.join(", "),
                    self.frames.len()
                )
            };
            self.summary = Some((now, most));
        }
        self.summary.as_ref().map_or("-", |(_, most)| most.as_str())
    }
}

/// A source path cut to what names it: `src/app.rs` for this app's own,
/// `egui/containers/scroll_area.rs` for a library's, never the folders of
/// the computer it was built on.
fn short_source(file: &str) -> String {
    let file = file.replace('\\', "/");
    if file.starts_with("src/") {
        return file;
    }
    match file.rfind("/src/") {
        Some(at) => {
            let library = file[..at].rsplit('/').next().unwrap_or_default();
            format!("{library}/{}", &file[at + "/src/".len()..])
        }
        None => file.rsplit('/').next().unwrap_or_default().to_owned(),
    }
}

/// Whether to ask the system not to slow the app down: only while the user
/// asked for full rate out of focus, the window is shown and not saving
/// energy, and a visualizer is moving in it. Otherwise the system's own
/// power choices stand, so the opt-out costs nothing when it buys nothing.
pub fn full_speed_wanted(full_rate_unfocused: bool, budget: Budget, moving: bool) -> bool {
    full_rate_unfocused && budget == Budget::Normal && moving
}

/// Holds the process out of Windows' power throttling (EcoQoS and timer
/// coarsening) while [`full_speed_wanted`]. Windows otherwise decides for
/// itself, and may slow a window that is out of focus even though it is
/// shown and moving. fastframe-power writes the same process setting for
/// the hidden window, and stops writing it for good if it finds someone
/// else's value there, so [`Self::around`] takes the opt-out off while
/// fastframe writes. The setting is `ProcessPowerThrottling`, written with
/// `SetProcessInformation`.
#[derive(Debug, Default)]
pub struct FullSpeed {
    held: bool,
}

impl FullSpeed {
    /// Whether the opt-out is in place.
    pub fn held(&self) -> bool {
        self.held
    }

    /// Puts the opt-out in place or takes it off.
    pub fn set(&mut self, hold: bool) {
        if hold != self.held && write_full_speed(hold) {
            self.held = hold;
        }
    }

    /// Runs `write`, which sets the process's power throttling itself,
    /// with the opt-out off, and puts it back afterwards if it was held.
    pub fn around(&mut self, write: impl FnOnce()) {
        let held = self.held;
        self.set(false);
        write();
        self.set(held);
    }
}

/// Writes the opt-out (`hold`) or hands the choice back to Windows; whether
/// the write took.
#[cfg(windows)]
fn write_full_speed(hold: bool) -> bool {
    use windows_sys::Win32::System::Threading::{
        GetCurrentProcess, PROCESS_POWER_THROTTLING_CURRENT_VERSION,
        PROCESS_POWER_THROTTLING_EXECUTION_SPEED,
        PROCESS_POWER_THROTTLING_IGNORE_TIMER_RESOLUTION, PROCESS_POWER_THROTTLING_STATE,
        ProcessPowerThrottling, SetProcessInformation,
    };
    // A set control bit with a clear state bit asks Windows never to
    // throttle that; a clear control bit leaves it to Windows.
    let control = if hold {
        PROCESS_POWER_THROTTLING_EXECUTION_SPEED | PROCESS_POWER_THROTTLING_IGNORE_TIMER_RESOLUTION
    } else {
        0
    };
    let state = PROCESS_POWER_THROTTLING_STATE {
        Version: PROCESS_POWER_THROTTLING_CURRENT_VERSION,
        ControlMask: control,
        StateMask: 0,
    };
    // SAFETY: the pseudo-handle needs no closing, and `state` is a valid
    // PROCESS_POWER_THROTTLING_STATE of the size given.
    let written = unsafe {
        SetProcessInformation(
            GetCurrentProcess(),
            ProcessPowerThrottling,
            (&raw const state).cast(),
            std::mem::size_of::<PROCESS_POWER_THROTTLING_STATE>() as u32,
        )
    };
    if written == 0 {
        log::debug!(
            "full speed not written: {}",
            std::io::Error::last_os_error()
        );
        return false;
    }
    log::debug!("full speed: {}", if hold { "held" } else { "released" });
    true
}

/// Other systems have no such setting to write; the state is kept so the
/// `frame-rate` verb reports the same thing everywhere.
#[cfg(not(windows))]
fn write_full_speed(_hold: bool) -> bool {
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The frame-rate verb names the call that asked for most frames
    /// lately, by its place in the source and never by the folders of the
    /// computer it was built on, and forgets calls older than its window.
    #[test]
    fn the_readout_names_what_asked_for_most_frames() {
        let start = std::time::Instant::now();
        let mut why = RepaintWhy::default();
        assert_eq!(why.most(start), "-");
        let spinner = egui::RepaintCause {
            file: "src\\theme.rs",
            line: 1131,
            reason: "".into(),
        };
        let scroll = egui::RepaintCause {
            file: "C:\\Users\\someone\\.cargo\\git\\egui\\crates\\egui\\src\\containers\\scroll_area.rs",
            line: 1267,
            reason: "".into(),
        };
        why.note(start, std::slice::from_ref(&scroll), false);
        for frame in 1..=3 {
            // A row asking twice in one frame counts once.
            why.note(
                start + std::time::Duration::from_millis(33 * frame),
                &[spinner.clone(), spinner.clone()],
                frame == 3,
            );
        }
        // Counted again once its last count is a second old.
        let later = start + std::time::Duration::from_millis(1200);
        assert_eq!(
            why.most(later),
            "src/theme.rs:1131 x3, egui/containers/scroll_area.rs:1267 x1; 1 of 4 frames asked at once"
        );

        // Long after, with the window still: no call is named.
        let much_later = later + FRAME_WINDOW * 2;
        why.note(much_later, &[], false);
        assert_eq!(why.most(much_later), "-");
        why.note(much_later, &[scroll.clone(), scroll], true);
        let next = much_later + std::time::Duration::from_secs(2);
        assert_eq!(
            why.most(next),
            "egui/containers/scroll_area.rs:1267 x1; 1 of 2 frames asked at once"
        );
    }

    #[test]
    fn the_frame_clock_counts_the_last_seconds() {
        let start = std::time::Instant::now();
        let mut clock = FrameClock::default();
        assert_eq!(clock.per_second(start), 0.0, "nothing drawn yet");
        // 60 frames a second for 5 seconds, then 20 a second for 4.
        for frame in 0..300 {
            clock.tick(start + std::time::Duration::from_secs_f64(f64::from(frame) / 60.0));
        }
        let fast = clock.per_second(start + std::time::Duration::from_secs(5));
        assert!((fast - 60.0).abs() < 1.0, "{fast}");
        for frame in 1..=80 {
            clock.tick(start + std::time::Duration::from_secs(5) + std::time::Duration::from_millis(50 * frame));
        }
        let slow = clock.per_second(start + std::time::Duration::from_secs(9));
        assert!((slow - 20.0).abs() < 1.0, "only the last seconds count: {slow}");
        assert_eq!(
            clock.per_second(start + std::time::Duration::from_secs(20)),
            0.0,
            "a window that stopped drawing reads 0"
        );
    }

    #[test]
    fn full_speed_only_while_asked_shown_and_moving() {
        assert!(full_speed_wanted(true, Budget::Normal, true));
        assert!(!full_speed_wanted(true, Budget::Saver, true), "the user is saving energy");
        assert!(!full_speed_wanted(false, Budget::Normal, true), "not asked for");
        assert!(!full_speed_wanted(true, Budget::Background, true), "nobody can see it");
        assert!(!full_speed_wanted(true, Budget::Normal, false), "nothing moving");
    }

    #[test]
    fn the_opt_out_steps_aside_while_another_writer_writes() {
        let mut speed = FullSpeed::default();
        speed.set(true);
        assert!(speed.held());
        let mut seen = None;
        speed.around(|| seen = Some(()));
        assert!(seen.is_some());
        assert!(speed.held(), "put back afterwards");
        speed.set(false);
        speed.around(|| {});
        assert!(!speed.held(), "not put in place by stepping aside");
        // Leave the test process as it found it.
    }

    /// The player bar and mini player visualizers keep the rate chosen in
    /// focus, halve it out of focus, draw at most 30 saving energy, and
    /// none while nobody can see them.
    #[test]
    fn the_visualizers_halve_their_rate_out_of_focus_and_stop_unseen() {
        let normal = Conditions::default();
        let saving = Conditions {
            saver: true,
            ..normal
        };
        assert_eq!(visualiser_fps(Budget::Normal, normal, 60), Some(60));
        assert_eq!(visualiser_fps(Budget::Normal, normal, 0), Some(0));
        assert_eq!(
            visualiser_fps(Budget::Saver, normal, 144),
            Some(72),
            "out of focus"
        );
        assert_eq!(visualiser_fps(Budget::Saver, normal, 0), Some(30));
        assert_eq!(
            visualiser_fps(Budget::Saver, saving, 144),
            Some(30),
            "saving energy"
        );
        assert_eq!(visualiser_fps(Budget::Saver, saving, 30), Some(15));
        assert_eq!(visualiser_fps(Budget::Background, normal, 60), None);
        assert_eq!(visualiser_fps(Budget::Background, normal, 0), None);
    }

    #[test]
    fn nothing_is_drawn_when_nobody_can_see_it() {
        let normal = Conditions::default();
        assert_eq!(budget(normal, true, true), Budget::Normal);
        assert_eq!(budget(normal, false, true), Budget::Background, "no window");
        for conditions in [
            Conditions {
                display_off: true,
                ..normal
            },
            Conditions {
                locked: true,
                ..normal
            },
        ] {
            assert_eq!(budget(conditions, true, true), Budget::Background);
        }
    }

    /// Demo runs and tests get a fixed `Power`, and the device's own state
    /// (Low Power Mode on a Mac) must not leak into what they see.
    #[test]
    fn a_fixed_monitor_keeps_its_conditions() {
        let given = Conditions {
            online: false,
            ..Conditions::default()
        };
        let power = Power::fixed(given);
        assert_eq!(power.conditions(), given);
    }

    #[test]
    fn saving_energy_or_losing_focus_halves_the_animations() {
        let normal = Conditions::default();
        let saving = Conditions {
            saver: true,
            ..normal
        };
        assert_eq!(budget(saving, true, true), Budget::Saver);
        assert_eq!(budget(normal, true, false), Budget::Saver);
        assert_eq!(
            budget(
                Conditions {
                    on_battery: true,
                    ..normal
                },
                true,
                true
            ),
            Budget::Normal,
            "battery alone is not a request to save"
        );
    }

    #[test]
    fn milkdrop_slows_down_with_the_system_not_the_main_window() {
        let normal = Conditions::default();
        assert_eq!(milkdrop_fps(normal, 60), 60);
        assert_eq!(milkdrop_fps(normal, 0), 0, "unlimited stays unlimited");
        let saving = Conditions {
            saver: true,
            ..normal
        };
        assert_eq!(milkdrop_fps(saving, 60), 30);
        assert_eq!(milkdrop_fps(saving, 0), 30);
        assert_eq!(milkdrop_fps(saving, 24), 24);
        let dark = Conditions {
            display_off: true,
            ..normal
        };
        assert_eq!(milkdrop_fps(dark, 60), 1);
    }

    /// #789: local playback holds off App Nap while it plays or loads, and
    /// lets go on pause, stop, an output error or a disconnection.
    #[test]
    fn only_local_playback_at_work_needs_an_activity() {
        let mut local = LocalState {
            connected: true,
            playback: Playback::Playing,
            ..LocalState::default()
        };
        assert!(playback_needs_activity(&local));
        local.playback = Playback::Loading;
        assert!(playback_needs_activity(&local));
        local.playback = Playback::Paused;
        local.loading = true;
        assert!(playback_needs_activity(&local), "the next track is loading");
        local.loading = false;
        for playback in [Playback::Paused, Playback::Stopped] {
            local.playback = playback;
            assert!(!playback_needs_activity(&local));
        }
        local.playback = Playback::Playing;
        local.error = Some("output unavailable".into());
        assert!(!playback_needs_activity(&local));
        local.error = None;
        local.connected = false;
        assert!(
            playback_needs_activity(&local),
            "a song playing on through a dropped session"
        );
        assert!(!playback_needs_activity(&LocalState::default()));
    }
}
