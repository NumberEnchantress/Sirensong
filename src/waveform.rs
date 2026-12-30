//! The seek bar's waveform: how loud each tenth of a second of a song is,
//! and how its sound divides between low, middle and high, heard while the
//! song plays here and kept on disk, so a song heard before shows whole.
//!
//! Spotify gives the player no song ahead of time (it comes encrypted, with
//! a key asked for at each play), so the waveform is what this player has
//! heard: a first play draws it in as it goes, a seek leaves a gap that a
//! later play fills, and nothing is asked of Spotify for it.

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Mutex, PoisonError};

use librespot_playback::{NUM_CHANNELS, SAMPLE_RATE};

/// The span of one bin.
pub const BIN_MS: u32 = 100;
const BIN_FRAMES: u64 = SAMPLE_RATE as u64 * BIN_MS as u64 / 1000;
/// Two hours: a longer item keeps no waveform.
pub const MAX_BINS: usize = 72_000;
/// Where low ends and high begins, in hertz.
const LOW_HZ: f32 = 250.0;
const HIGH_HZ: f32 = 2_500.0;
/// The file's first bytes, with its version.
const MAGIC: &[u8; 4] = b"SWF1";

/// A tenth of a second. A `peak` of zero is a bin not yet heard; heard
/// silence keeps a peak of one. Each band is the square root of its RMS
/// level, so a quiet band still shows in the colour.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Bin {
    pub peak: u8,
    pub low: u8,
    pub mid: u8,
    pub high: u8,
}

impl Bin {
    pub fn heard(self) -> bool {
        self.peak > 0
    }

    /// The low, middle and high bands' RMS, undoing the square root they
    /// are kept with.
    pub fn bands(self) -> [f32; 3] {
        [self.low, self.mid, self.high].map(|value| {
            let value = f32::from(value) / 255.0;
            value * value
        })
    }

    /// How loud the bin sounds, in decibels below full scale: from the
    /// sound in its bands, not its peak, as a mastered song peaks near full
    /// scale almost all the way through.
    pub fn loudness_db(self) -> f32 {
        let [low, mid, high] = self.bands();
        let rms = (low * low + mid * mid + high * high).sqrt();
        20.0 * rms.max(1e-5).log10()
    }
}

/// What each band holds of pink noise's power, the low band's as one: the
/// sound every octave holds alike, which a colour scale centres on.
const PINK_POWER: [f32; 3] = [1.0, 0.518, 0.415];

/// Where sound's power centres across the three bands, after evening them
/// against pink noise: 0 all bass, 0.5 as even as pink noise, 1 all treble.
/// It reads all three bands, so a song of bass and cymbals with little
/// between does not sit where one of middle sound alone does.
pub fn centre(powers: [f32; 3]) -> f32 {
    let [low, mid, high] = [0, 1, 2].map(|band| powers[band] / PINK_POWER[band]);
    let total = low + mid + high;
    if total > 0.0 {
        (mid + 2.0 * high) / total / 2.0
    } else {
        0.5
    }
}

/// The least spread of loudness the seek bar's heights stretch over, so a
/// song kept at one loudness throughout is not stretched into jumps, while
/// one whose sections differ by a few decibels still shows them.
const LEAST_SPREAD_DB: f32 = 4.0;
/// The most spread the heights cover: what is further below is short.
const MOST_SPREAD_DB: f32 = 36.0;
/// Room above the loudest part, a share of the spread and at least
/// [`LEAST_ROOM_DB`], so the loud parts keep their shape instead of
/// standing as flat blocks at the top.
const ROOM_SHARE: f32 = 0.03;
const LEAST_ROOM_DB: f32 = 0.3;
/// Bars further below the loudest than this are silence, left out of the
/// song's quiet end so a quiet intro or fade does not flatten the rest.
const SILENCE_BELOW_DB: f32 = 60.0;
/// Where sound centres, from [`centre`], at the colour scale's far end: all
/// music sits well below pink noise's balance, the brightest near 0.6.
const COLOUR_SCALE: f32 = 0.6;
/// The least share of the colour scale a song's own range covers: a song
/// whose sound changes little is spread about its place on the scale,
/// at most [`MOST_COLOUR_GAIN`] times, so its sections still differ.
const LEAST_COLOUR_RANGE: f32 = 0.6;
const MOST_COLOUR_GAIN: f32 = 4.0;
/// How long, in seconds, the heights and the colours are evened out over,
/// so the bar shows a song's sections rather than every beat: the colours,
/// which tell a verse from a chorus, over longer than the heights.
const LOUDNESS_SMOOTHING_S: f32 = 0.5;
const TONE_SMOOTHING_S: f32 = 1.5;
/// The shortest bar, a share of the tallest.
const LEAST_HEIGHT: f32 = 0.05;
/// How strongly the heights favour the loud parts: above 1, the quieter
/// sections sink further below the loud ones.
const HEIGHT_CURVE: f32 = 1.6;

/// One bar of the seek bar: its height, a share of the tallest, and where
/// its sound falls on the colour scale, 0 bass to 1 bright: one scale for
/// every song, so a bass-heavy song is warm and a bright one cool.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Section {
    pub height: f32,
    pub tone: f32,
}

impl Wave {
    /// What has been heard of the song as `count` bars, None for a bar not
    /// heard yet. Each bar's loudness is its bins' mean power, not their
    /// loudest, and the loudness and brightness are evened out over a
    /// moment. The heights run in decibels from the song's own quiet parts
    /// to a little above its loudest: a mastered song is loud all the way
    /// through, and drawn from its peaks it stood as a row of equal blocks.
    /// The colours keep one scale for every song, spread about the song's
    /// place on it when its sound changes little.
    pub fn sections(&self, count: usize) -> Vec<Option<Section>> {
        let count = count.max(1);
        let total = self.bins.len();
        let mut levels = vec![None; count];
        let mut tones = vec![None; count];
        for index in 0..count {
            let from = (index * total / count).min(total);
            let to = ((index + 1) * total / count).max(from + 1).min(total);
            let heard: Vec<Bin> = self.bins[from..to]
                .iter()
                .copied()
                .filter(|bin| bin.heard())
                .collect();
            if heard.is_empty() {
                continue;
            }
            let power = heard
                .iter()
                .map(|bin| 10f32.powf(bin.loudness_db() / 10.0))
                .sum::<f32>()
                / heard.len() as f32;
            levels[index] = Some(10.0 * power.max(1e-12).log10());
            let mut powers = [0.0; 3];
            for bin in &heard {
                for (sum, band) in powers.iter_mut().zip(bin.bands()) {
                    *sum += band * band;
                }
            }
            tones[index] = Some(centre(powers));
        }
        let seconds = (self.duration_ms as f32 / 1000.0 / count as f32).max(f32::EPSILON);
        let levels = smoothed(&levels, LOUDNESS_SMOOTHING_S / seconds);
        let tones = smoothed(&tones, TONE_SMOOTHING_S / seconds);
        let Some(loudest) = levels.iter().flatten().copied().reduce(f32::max) else {
            return vec![None; count];
        };
        let mut sounding: Vec<f32> = levels
            .iter()
            .flatten()
            .copied()
            .filter(|level| *level > loudest - SILENCE_BELOW_DB)
            .collect();
        let mut shades: Vec<f32> = tones.iter().flatten().copied().collect();
        let loud = share(&mut sounding, 0.995).unwrap_or(loudest);
        let quiet = share(&mut sounding, 0.02).unwrap_or(loud);
        let spread = (loud - quiet).clamp(LEAST_SPREAD_DB, MOST_SPREAD_DB);
        let room = (ROOM_SHARE * spread).max(LEAST_ROOM_DB);
        let top = loud + room;
        let bottom = loud - spread - room;
        let middle = share(&mut shades, 0.5).unwrap_or(0.5);
        let range = share(&mut shades, 0.97).unwrap_or(middle)
            - share(&mut shades, 0.03).unwrap_or(middle);
        let gain = (LEAST_COLOUR_RANGE * COLOUR_SCALE / range.max(f32::EPSILON))
            .clamp(1.0, MOST_COLOUR_GAIN);
        levels
            .iter()
            .zip(&tones)
            .map(|(level, tone)| {
                let share = ((level.as_ref()? - bottom) / (top - bottom)).clamp(0.0, 1.0);
                let tone = middle + gain * (tone.as_ref()? - middle);
                Some(Section {
                    height: LEAST_HEIGHT + (1.0 - LEAST_HEIGHT) * share.powf(HEIGHT_CURVE),
                    tone: (tone / COLOUR_SCALE).clamp(0.0, 1.0),
                })
            })
            .collect()
    }

    /// What [`Wave::sections`] gives as `count` bars, but each bar settled
    /// before, kept in `held`, as it was. A bar is settled once it and the
    /// bars its height and colour are evened out with have been heard: from
    /// then on only the song's scale would move it, and the scale follows
    /// what has been heard so far, so every bar already drawn would grow,
    /// shrink and change colour as the song plays (round 181: the seek bar
    /// is meant to hold still while it plays). `held` starts over when its
    /// length is not `count`; a bar not heard now is not drawn, held or not.
    pub fn held_sections(
        &self,
        count: usize,
        held: &mut Vec<Option<Section>>,
    ) -> Vec<Option<Section>> {
        let mut fresh = self.sections(count);
        let count = fresh.len();
        if held.len() != count {
            *held = vec![None; count];
        }
        let reach = self.reach(count);
        let heard = fresh.iter().map(Option::is_some).collect::<Vec<_>>();
        for (index, section) in fresh.iter_mut().enumerate() {
            if section.is_none() {
                continue;
            }
            match held[index] {
                Some(kept) => *section = Some(kept),
                None => {
                    let first = index.saturating_sub(reach);
                    let last = (index + reach).min(count - 1);
                    if heard[first..=last].iter().all(|heard| *heard) {
                        held[index] = *section;
                    }
                }
            }
        }
        fresh
    }

    /// How many bars on either side of one, with the song as `count` bars,
    /// go into its evened-out height and colour, and one more for the bar
    /// still being heard.
    pub(crate) fn reach(&self, count: usize) -> usize {
        let seconds =
            (self.duration_ms as f32 / 1000.0 / count.max(1) as f32).max(f32::EPSILON);
        let width = LOUDNESS_SMOOTHING_S.max(TONE_SMOOTHING_S) / seconds;
        let evened = if width < 0.5 {
            0
        } else {
            (width * 2.0).ceil() as usize
        };
        evened + 1
    }
}

/// `values` evened out with a bell `width` places wide on either side,
/// what is missing left out and left missing.
fn smoothed(values: &[Option<f32>], width: f32) -> Vec<Option<f32>> {
    if width < 0.5 {
        return values.to_vec();
    }
    let reach = (width * 2.0).ceil() as usize;
    (0..values.len())
        .map(|index| {
            values[index]?;
            let (mut sum, mut weight) = (0.0, 0.0);
            let first = index.saturating_sub(reach);
            let last = (index + reach + 1).min(values.len());
            for (other, value) in values[first..last].iter().enumerate() {
                if let Some(value) = value {
                    let away = (first + other) as f32 - index as f32;
                    let bell = (-(away * away) / (2.0 * width * width)).exp();
                    sum += value * bell;
                    weight += bell;
                }
            }
            Some(sum / weight)
        })
        .collect()
}

/// The value `fraction` of the way up `values`, which it reorders.
fn share(values: &mut [f32], fraction: f32) -> Option<f32> {
    let last = values.len().checked_sub(1)?;
    let index = (last as f32 * fraction).round() as usize;
    Some(*values.select_nth_unstable_by(index, f32::total_cmp).1)
}

/// One song's bins.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Wave {
    pub uri: String,
    pub duration_ms: u32,
    pub bins: Vec<Bin>,
}

impl Wave {
    pub fn new(uri: &str, duration_ms: u32) -> Option<Self> {
        let count = duration_ms.div_ceil(BIN_MS) as usize;
        (count > 0 && count <= MAX_BINS).then(|| Self {
            uri: uri.to_string(),
            duration_ms,
            bins: vec![Bin::default(); count],
        })
    }

    pub fn heard(&self) -> usize {
        self.bins.iter().filter(|bin| bin.heard()).count()
    }

    /// Takes `other`'s bins where this one has not heard its own. Waves of
    /// another song are left out, and so are lengths more than a fiftieth
    /// apart: a song whose length changed is heard again, while the few
    /// milliseconds one copy of a song differs from another are not.
    pub fn fill_from(&mut self, other: &Wave) -> bool {
        if other.uri != self.uri || !same_length(self.bins.len(), other.bins.len()) {
            return false;
        }
        let mut changed = false;
        for (mine, theirs) in self.bins.iter_mut().zip(&other.bins) {
            if !mine.heard() && theirs.heard() {
                *mine = *theirs;
                changed = true;
            }
        }
        changed
    }

    /// The file's bytes: the magic, the length in milliseconds, then four
    /// bytes a bin.
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut bytes = Vec::with_capacity(8 + self.bins.len() * 4);
        bytes.extend_from_slice(MAGIC);
        bytes.extend_from_slice(&self.duration_ms.to_le_bytes());
        for bin in &self.bins {
            bytes.extend_from_slice(&[bin.peak, bin.low, bin.mid, bin.high]);
        }
        bytes
    }

    /// A wave read back, or None for a file of another version or length.
    pub fn from_bytes(uri: &str, bytes: &[u8]) -> Option<Self> {
        let (head, rest) = bytes.split_at_checked(8)?;
        if &head[..4] != MAGIC {
            return None;
        }
        let duration_ms = u32::from_le_bytes(head[4..8].try_into().ok()?);
        let mut wave = Self::new(uri, duration_ms)?;
        if rest.len() != wave.bins.len() * 4 {
            return None;
        }
        for (bin, &[peak, low, mid, high]) in wave.bins.iter_mut().zip(rest.as_chunks::<4>().0) {
            *bin = Bin {
                peak,
                low,
                mid,
                high,
            };
        }
        Some(wave)
    }
}

/// What the player said, for the recorder to follow before its next sound.
#[derive(Clone, Debug, PartialEq)]
pub enum Mark {
    /// A song started, from its beginning.
    Track { uri: String, duration_ms: u32 },
    /// The song plays on from here.
    At { position_ms: u32 },
    /// Nothing plays.
    Stopped,
}

/// The current bin as it is heard.
#[derive(Default)]
struct Gather {
    bin: Option<usize>,
    peak: f32,
    low: f32,
    mid: f32,
    high: f32,
    frames: u32,
}

#[derive(Default)]
struct State {
    wave: Option<Wave>,
    /// Frames from the start of the song to the next one heard.
    frame: u64,
    gather: Gather,
    /// The filters' memories: the low band, and everything below high.
    below_low: f32,
    below_high: f32,
    /// Songs left behind with something heard, for the app to keep.
    finished: Vec<Wave>,
}

/// Records the playing song's waveform from the player's sound. The player
/// thread calls [`Self::record`]; the app reads [`Self::current`] and takes
/// [`Self::take_finished`] to keep.
#[derive(Default)]
pub struct Recorder {
    on: AtomicBool,
    state: Mutex<State>,
    /// Bumped whenever the playing song's waveform changes, so the bar
    /// copies it only then.
    version: AtomicU64,
    /// Bumped at each play of a song, the same song again too, and when
    /// what was heard is let go of, so the seek bar's held bars settle
    /// afresh (round 181).
    plays: AtomicU64,
}

impl std::fmt::Debug for Recorder {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Recorder")
    }
}

/// The share of a one-pole filter's step at `hz`.
fn step(hz: f32) -> f32 {
    1.0 - (-2.0 * std::f32::consts::PI * hz / SAMPLE_RATE as f32).exp()
}

fn level(value: f32) -> u8 {
    (value.clamp(0.0, 1.0) * 255.0).round() as u8
}

impl Recorder {
    fn state(&self) -> std::sync::MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Records only while the setting is on: off, the player's sound is not
    /// looked at and nothing is kept.
    pub fn set_on(&self, on: bool) {
        if !self.on.swap(on, Ordering::Relaxed) || on {
            return;
        }
        let mut state = self.state();
        state.wave = None;
        state.gather = Gather::default();
        state.finished.clear();
        self.version.fetch_add(1, Ordering::Relaxed);
        self.plays.fetch_add(1, Ordering::Relaxed);
    }

    pub fn is_on(&self) -> bool {
        self.on.load(Ordering::Relaxed)
    }

    pub fn version(&self) -> u64 {
        self.version.load(Ordering::Relaxed)
    }

    /// Which play of a song this is: it changes when a song starts, the
    /// same one again too, and when what was heard is let go of.
    pub fn plays(&self) -> u64 {
        self.plays.load(Ordering::Relaxed)
    }

    /// Follows the player: a new song, a seek, a stop.
    pub fn mark(&self, mark: Mark) {
        if !self.is_on() {
            return;
        }
        let mut state = self.state();
        Self::close_bin(&mut state);
        match mark {
            Mark::Track { uri, duration_ms } => {
                Self::finish(&mut state);
                state.wave = Wave::new(&uri, duration_ms);
                state.frame = 0;
                state.below_low = 0.0;
                state.below_high = 0.0;
                self.plays.fetch_add(1, Ordering::Relaxed);
            }
            Mark::At { position_ms } => {
                state.frame = u64::from(position_ms) * u64::from(SAMPLE_RATE) / 1000;
            }
            Mark::Stopped => Self::finish(&mut state),
        }
        self.version.fetch_add(1, Ordering::Relaxed);
    }

    /// Hears interleaved stereo sound, scaled by `gain`.
    pub fn record(&self, interleaved: &[f64], gain: f32) {
        if !self.is_on() {
            return;
        }
        let mut state = self.state();
        if state.wave.is_none() {
            return;
        }
        let channels = NUM_CHANNELS as usize;
        let (low_step, high_step) = (step(LOW_HZ), step(HIGH_HZ));
        let mut closed = false;
        for frame in interleaved.chunks_exact(channels) {
            let sum: f64 = frame.iter().sum();
            let sample = (sum / channels as f64) as f32 * gain;
            state.below_low += low_step * (sample - state.below_low);
            state.below_high += high_step * (sample - state.below_high);
            let low = state.below_low;
            let mid = state.below_high - state.below_low;
            let high = sample - state.below_high;
            let bin = (state.frame / BIN_FRAMES) as usize;
            if state.gather.bin != Some(bin) {
                closed |= Self::close_bin(&mut state);
                state.gather.bin = Some(bin);
            }
            let gather = &mut state.gather;
            gather.peak = gather.peak.max(sample.abs());
            gather.low += low * low;
            gather.mid += mid * mid;
            gather.high += high * high;
            gather.frames += 1;
            state.frame += 1;
        }
        if closed {
            self.version.fetch_add(1, Ordering::Relaxed);
        }
    }

    /// Writes the bin being heard into the wave: a bin heard only in part,
    /// as around a seek, keeps the louder of what it had and what was heard.
    fn close_bin(state: &mut State) -> bool {
        let gather = std::mem::take(&mut state.gather);
        let (Some(index), Some(wave)) = (gather.bin, state.wave.as_mut()) else {
            return false;
        };
        if gather.frames == 0 {
            return false;
        }
        let Some(bin) = wave.bins.get_mut(index) else {
            return false;
        };
        let frames = gather.frames as f32;
        let heard = Bin {
            peak: level(gather.peak).max(1),
            low: level((gather.low / frames).sqrt().sqrt()),
            mid: level((gather.mid / frames).sqrt().sqrt()),
            high: level((gather.high / frames).sqrt().sqrt()),
        };
        *bin = if bin.heard() {
            Bin {
                peak: bin.peak.max(heard.peak),
                low: bin.low.max(heard.low),
                mid: bin.mid.max(heard.mid),
                high: bin.high.max(heard.high),
            }
        } else {
            heard
        };
        true
    }

    fn finish(state: &mut State) {
        if let Some(wave) = state.wave.take()
            && wave.heard() > 0
        {
            state.finished.push(wave);
        }
    }

    /// A copy of the playing song's waveform, when it is `uri`.
    pub fn current(&self, uri: &str) -> Option<Wave> {
        let state = self.state();
        state.wave.as_ref().filter(|wave| wave.uri == uri).cloned()
    }

    /// Fills the playing song's unheard bins from its copy on disk.
    pub fn fill_from(&self, kept: &Wave) {
        let mut state = self.state();
        if let Some(wave) = state.wave.as_mut()
            && wave.fill_from(kept)
        {
            self.version.fetch_add(1, Ordering::Relaxed);
        }
    }

    /// Lets go of everything heard, as when the kept waveforms are cleared:
    /// the playing song starts over from where it is.
    pub fn forget(&self) {
        let mut state = self.state();
        state.finished.clear();
        if let Some(wave) = state.wave.as_mut() {
            wave.bins.fill(Bin::default());
        }
        self.version.fetch_add(1, Ordering::Relaxed);
        self.plays.fetch_add(1, Ordering::Relaxed);
    }

    /// The songs left behind since last asked, to keep on disk.
    pub fn take_finished(&self) -> Vec<Wave> {
        std::mem::take(&mut self.state().finished)
    }

    /// The playing song's waveform as heard so far, to keep on disk now,
    /// as when the app closes.
    pub fn playing(&self) -> Option<Wave> {
        self.state()
            .wave
            .as_ref()
            .filter(|wave| wave.heard() > 0)
            .cloned()
    }
}

/// Whether two waves this many bins long are one song's: within a fiftieth
/// of each other, a bin at least.
fn same_length(mine: usize, theirs: usize) -> bool {
    mine.abs_diff(theirs) <= (mine / 50).max(1)
}

/// How much of the waveforms is kept at most: ten thousand songs at about
/// ten kilobytes each fit twice over. Past it the longest unused go first.
pub const KEEP_BYTES: u64 = 200 * 1024 * 1024;

fn hashed(dir: &std::path::Path, key: &str, extension: &str) -> std::path::PathBuf {
    use sha1::Digest;
    let key = sha1::Sha1::digest(key.as_bytes());
    let name: String = key.iter().map(|byte| format!("{byte:02x}")).collect();
    dir.join(format!("{name}.{extension}"))
}

/// The waveform's file for `uri` in `dir`.
pub fn file(dir: &std::path::Path, uri: &str) -> std::path::PathBuf {
    hashed(dir, uri, "wave")
}

/// What one song is called wherever it appears, on any album: its artists
/// and title, without case. Kept only as a hash, as a file's name.
pub fn alias(artists: &[&str], title: &str) -> Option<String> {
    let title = title.trim().to_lowercase();
    if title.is_empty() || artists.is_empty() {
        return None;
    }
    let artists: Vec<String> = artists
        .iter()
        .map(|name| name.trim().to_lowercase())
        .collect();
    Some(format!("{}\n{title}", artists.join("\n")))
}

/// The waveform kept for `uri`, if any.
pub fn read(dir: &std::path::Path, uri: &str) -> Option<Wave> {
    let path = file(dir, uri);
    let bytes = std::fs::read(&path).ok()?;
    crate::keep::used(&path);
    Wave::from_bytes(uri, &bytes)
}

/// The waveform kept for `uri`, or failing that for the same song heard
/// from another album, `duration_ms` long give or take a fiftieth.
pub fn read_as(
    dir: &std::path::Path,
    uri: &str,
    alias: Option<&str>,
    duration_ms: u32,
) -> Option<Wave> {
    if let Some(wave) = read(dir, uri) {
        return Some(wave);
    }
    let path = hashed(dir, alias?, "alias");
    let other = std::fs::read_to_string(&path).ok()?;
    crate::keep::used(&path);
    let other = other.trim();
    if other == uri {
        return None;
    }
    let mut wave = read(dir, other)?;
    let count = duration_ms.div_ceil(BIN_MS) as usize;
    if !same_length(count, wave.bins.len()) {
        return None;
    }
    wave.uri = uri.to_string();
    wave.duration_ms = duration_ms;
    wave.bins.resize(count, Bin::default());
    Some(wave)
}

/// Keeps `wave`, joined with what was kept before, written whole or not at
/// all, and under `alias` too, so the song shows its shape from any album.
pub fn store(dir: &std::path::Path, wave: &Wave, alias: Option<&str>) -> std::io::Result<()> {
    let mut wave = wave.clone();
    if let Some(kept) = read(dir, &wave.uri) {
        wave.fill_from(&kept);
    }
    std::fs::create_dir_all(dir)?;
    let path = file(dir, &wave.uri);
    let partial = path.with_extension("wave.part");
    std::fs::write(&partial, wave.to_bytes())?;
    std::fs::rename(&partial, &path)?;
    if let Some(alias) = alias {
        let path = hashed(dir, alias, "alias");
        if std::fs::read_to_string(&path).ok().as_deref() != Some(wave.uri.as_str()) {
            std::fs::write(&path, &wave.uri)?;
        }
    }
    Ok(())
}

/// Deletes the longest unused waveforms until what is kept fits in `limit`.
/// Returns the bytes freed.
pub fn trim(dir: &std::path::Path, limit: u64) -> u64 {
    let mut files: Vec<_> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|entry| {
            let metadata = entry.metadata().ok()?;
            metadata.is_file().then(|| {
                let used = metadata.modified().unwrap_or(std::time::UNIX_EPOCH);
                (used, metadata.len(), entry.path())
            })
        })
        .collect();
    let mut total: u64 = files.iter().map(|(_, bytes, _)| bytes).sum();
    files.sort();
    let mut freed = 0;
    for (_, bytes, path) in files {
        if total <= limit {
            break;
        }
        if std::fs::remove_file(&path).is_ok() {
            total -= bytes;
            freed += bytes;
        }
    }
    freed
}

/// [`trim`] to [`KEEP_BYTES`] on the first call and every 64th after: the
/// folder is read whole only now and then, not at every song.
pub fn trim_now_and_then(dir: &std::path::Path) {
    static STORES: AtomicU64 = AtomicU64::new(0);
    if STORES.fetch_add(1, Ordering::Relaxed).is_multiple_of(64) {
        trim(dir, KEEP_BYTES);
    }
}

/// Deletes every kept waveform, as the listener asked. Returns the bytes
/// freed.
pub fn clear(dir: &std::path::Path) -> std::io::Result<u64> {
    if !dir.exists() {
        return Ok(0);
    }
    Ok(trim(dir, 0))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tone(hz: f32, frames: usize, amplitude: f32) -> Vec<f64> {
        (0..frames)
            .flat_map(|index| {
                let value = (2.0 * std::f32::consts::PI * hz * index as f32 / SAMPLE_RATE as f32)
                    .sin()
                    * amplitude;
                [f64::from(value); 2]
            })
            .collect()
    }

    fn recorder() -> Recorder {
        let recorder = Recorder::default();
        recorder.set_on(true);
        recorder.mark(Mark::Track {
            uri: "spotify:track:a".into(),
            duration_ms: 1_000,
        });
        recorder
    }

    /// One sample at full scale every `every` frames: a peak as high as a
    /// loud tone's, with almost no sound.
    fn clicks(frames: usize, every: usize) -> Vec<f64> {
        (0..frames)
            .flat_map(|index| [if index % every == 0 { 1.0 } else { 0.0 }; 2])
            .collect()
    }

    /// Each play of a song is its own, the same song again too, and so is
    /// what is heard after letting go of what was (cleared, or recording
    /// turned off and on): the seek bar's held bars settle afresh on each.
    /// A seek or more sound heard is the same play.
    #[test]
    fn a_song_played_again_is_another_play() {
        let recorder = recorder();
        let first = recorder.plays();
        recorder.mark(Mark::At { position_ms: 500 });
        recorder.record(&clicks(BIN_FRAMES as usize * 2, 7), 1.0);
        assert_eq!(recorder.plays(), first, "a seek and sound are the same play");
        recorder.mark(Mark::Track {
            uri: "spotify:track:a".into(),
            duration_ms: 1_000,
        });
        let again = recorder.plays();
        assert_ne!(again, first, "the same song again");
        recorder.forget();
        let forgotten = recorder.plays();
        assert_ne!(forgotten, again, "let go of");
        recorder.set_on(true);
        assert_eq!(recorder.plays(), forgotten, "on while on changes nothing");
        recorder.set_on(false);
        assert_ne!(recorder.plays(), forgotten, "off and on again");
    }

    /// Round 181: while a song plays for the first time, a louder part
    /// coming in moves the scale, which moved every bar already drawn. Held,
    /// the bars heard before keep their height and colour; only the bar at
    /// the edge of what is heard may still change.
    #[test]
    fn bars_heard_before_hold_still_as_the_song_goes_on() {
        let recorder = Recorder::default();
        recorder.set_on(true);
        recorder.mark(Mark::Track {
            uri: "spotify:track:a".into(),
            duration_ms: 60_000,
        });
        let count = 120;
        let second = BIN_FRAMES as usize * 10;
        let mut held = Vec::new();
        let mut before: Vec<Option<Section>> = Vec::new();
        let mut moved_unheld = false;
        for step in 0..12 {
            // A quiet intro, then louder and brighter parts.
            let (hz, amplitude) = match step {
                0..=3 => (200.0, 0.05),
                4..=7 => (1_000.0, 0.4),
                _ => (5_000.0, 1.0),
            };
            recorder.record(&tone(hz, second * 4, amplitude), 1.0);
            let wave = recorder.current("spotify:track:a").unwrap();
            let fresh = wave.sections(count);
            let shown = wave.held_sections(count, &mut held);
            let edge = shown.iter().rposition(Option::is_some).unwrap();
            let reach = wave.reach(count);
            for (index, (was, is)) in before.iter().zip(&shown).enumerate() {
                if let (Some(was), Some(is)) = (was, is)
                    && index + reach < edge.saturating_sub(reach)
                {
                    assert_eq!(was, is, "step {step}, bar {index} of {edge}");
                }
            }
            moved_unheld |= before
                .iter()
                .zip(&fresh)
                .any(|(was, is)| matches!((was, is), (Some(was), Some(is)) if was != is));
            before = shown;
        }
        assert!(moved_unheld, "without holding, the louder parts move the bars before them");
    }

    /// A song that peaks at full scale all the way through, as a mastered
    /// one does, drew as a row of equal blocks in one colour. Its loud and
    /// quiet parts now stand apart, and its bass and bright parts take
    /// colours from either end.
    #[test]
    fn a_song_peaking_throughout_still_shows_its_loud_and_quiet_parts() {
        let recorder = Recorder::default();
        recorder.set_on(true);
        recorder.mark(Mark::Track {
            uri: "spotify:track:a".into(),
            duration_ms: 40_000,
        });
        let section = BIN_FRAMES as usize * 100;
        recorder.record(&tone(1_000.0, section, 1.0), 1.0);
        recorder.record(&clicks(section, 441), 1.0);
        recorder.record(&tone(80.0, section, 1.0), 1.0);
        recorder.record(&tone(6_000.0, section, 1.0), 1.0);
        recorder.mark(Mark::Stopped);
        let wave = recorder.take_finished().pop().unwrap();
        assert!(
            wave.bins.iter().all(|bin| bin.peak >= 250),
            "every part peaks at full scale"
        );
        let bars = wave.sections(40);
        let height = |bar: usize| bars[bar].unwrap().height;
        let tone_of = |bar: usize| bars[bar].unwrap().tone;
        for loud in [5, 25, 35] {
            assert!(
                height(loud) - height(15) > 0.5,
                "loud {} against quiet {}",
                height(loud),
                height(15)
            );
        }
        assert!(tone_of(25) < 0.2, "the bass is warm: {}", tone_of(25));
        assert!(tone_of(35) > 0.8, "the treble is cool: {}", tone_of(35));
    }

    /// A song whose sections differ by only a few decibels, as most do
    /// once mastered, still shows them as short and tall stretches, and a
    /// moment's dip inside a section is evened out rather than drawn.
    #[test]
    fn sections_a_few_decibels_apart_stand_apart() {
        let mut wave = Wave::new("spotify:track:a", 60_000).unwrap();
        for (index, bin) in wave.bins.iter_mut().enumerate() {
            // Thirty seconds of verse, then a chorus about 4 dB louder.
            let mut level = if index < 300 { 150 } else { 190 };
            if index == 450 {
                level = 120;
            }
            *bin = Bin {
                peak: 255,
                low: level,
                mid: level,
                high: level,
            };
        }
        let bars = wave.sections(120);
        let height = |bar: usize| bars[bar].unwrap().height;
        assert!(height(30) < 0.2, "the verse is short: {}", height(30));
        assert!(height(80) > 0.8, "the chorus is tall: {}", height(80));
        assert!(height(80) < 0.95, "with room above it: {}", height(80));
        assert!(height(90) > 0.6, "the dip is evened out: {}", height(90));
    }

    /// A long quiet intro is left out of the song's quiet end, so the
    /// music after it still spreads from short bars to tall.
    #[test]
    fn a_silent_intro_does_not_flatten_the_music() {
        let mut wave = Wave::new("spotify:track:a", 40_000).unwrap();
        for (index, bin) in wave.bins.iter_mut().enumerate() {
            let level = if index < 100 {
                0
            } else {
                60 + ((index - 100) / 10) as u8 * 6
            };
            *bin = Bin {
                peak: 255,
                low: level,
                mid: level,
                high: level,
            };
        }
        let bars = wave.sections(40);
        let height = |bar: usize| bars[bar].unwrap().height;
        assert!(
            height(11) < 0.2,
            "the quietest music is short: {}",
            height(11)
        );
        assert!(
            height(39) > 0.8 && height(39) < 0.97,
            "the loudest is tall, with room above: {}",
            height(39)
        );
        assert!(height(25) > 0.15 && height(25) < 0.9, "{}", height(25));
        assert!(
            Wave::new("spotify:track:a", 4_000)
                .unwrap()
                .sections(10)
                .iter()
                .all(Option::is_none)
        );
    }

    /// Every song keeps one colour scale: a song of bass sits warm and one
    /// of treble cool, while a song whose sound hardly changes is spread
    /// about its place so its sections still differ.
    #[test]
    fn songs_share_one_colour_scale() {
        let song = |low: [u8; 2], high: [u8; 2]| {
            let mut wave = Wave::new("spotify:track:a", 60_000).unwrap();
            for (index, bin) in wave.bins.iter_mut().enumerate() {
                let part = usize::from(index >= 300);
                *bin = Bin {
                    peak: 255,
                    low: low[part],
                    mid: 120,
                    high: high[part],
                };
            }
            let bars = wave.sections(60);
            [bars[10].unwrap().tone, bars[50].unwrap().tone]
        };
        let bassy = song([220, 210], [40, 60]);
        let bright = song([60, 50], [200, 210]);
        assert!(
            bassy[0].max(bassy[1]) < bright[0].min(bright[1]),
            "bass {bassy:?} warmer than treble {bright:?}"
        );
        // Its two parts differ by under a twentieth of the scale; spread
        // about its place, they differ by four times that.
        assert!(
            bassy[1] - bassy[0] > 0.14,
            "a small change still shows: {bassy:?}"
        );
        assert!(centre([1.0, 0.0, 0.0]) < 0.01);
        assert!(centre([0.0, 0.0, 1.0]) > 0.99);
        assert!((centre(PINK_POWER) - 0.5).abs() < 0.01, "pink is the middle");
    }

    #[test]
    fn a_song_is_ten_bins_a_second_and_unheard_until_played() {
        let recorder = recorder();
        let wave = recorder.current("spotify:track:a").unwrap();
        assert_eq!(wave.bins.len(), 10);
        assert_eq!(wave.heard(), 0);
    }

    #[test]
    fn what_plays_fills_its_bins_and_a_seek_moves_on() {
        let recorder = recorder();
        recorder.record(&tone(440.0, BIN_FRAMES as usize * 2, 0.5), 1.0);
        recorder.mark(Mark::At { position_ms: 700 });
        recorder.record(&tone(440.0, BIN_FRAMES as usize, 0.5), 1.0);
        recorder.mark(Mark::At { position_ms: 0 });
        let wave = recorder.current("spotify:track:a").unwrap();
        let heard: Vec<bool> = wave.bins.iter().map(|bin| bin.heard()).collect();
        assert_eq!(
            heard,
            [
                true, true, false, false, false, false, false, true, false, false
            ]
        );
        assert!(
            (127..=128).contains(&wave.bins[0].peak),
            "{:?}",
            wave.bins[0]
        );
    }

    #[test]
    fn low_and_high_sounds_land_in_their_bands() {
        let recorder = recorder();
        recorder.record(&tone(60.0, BIN_FRAMES as usize, 0.5), 1.0);
        recorder.record(&tone(8_000.0, BIN_FRAMES as usize, 0.5), 1.0);
        recorder.mark(Mark::Stopped);
        let wave = recorder.take_finished().pop().unwrap();
        let (bass, treble) = (wave.bins[0], wave.bins[1]);
        assert!(bass.low > bass.high * 2, "{bass:?}");
        assert!(treble.high > treble.low * 2, "{treble:?}");
    }

    #[test]
    fn off_hears_nothing_and_keeps_nothing() {
        let recorder = recorder();
        recorder.set_on(false);
        recorder.mark(Mark::Track {
            uri: "spotify:track:b".into(),
            duration_ms: 1_000,
        });
        recorder.record(&tone(440.0, BIN_FRAMES as usize, 0.5), 1.0);
        assert!(recorder.current("spotify:track:b").is_none());
        assert!(recorder.take_finished().is_empty());
    }

    #[test]
    fn a_song_left_behind_is_handed_over_to_keep() {
        let recorder = recorder();
        recorder.record(&tone(440.0, BIN_FRAMES as usize, 0.5), 1.0);
        recorder.mark(Mark::Track {
            uri: "spotify:track:b".into(),
            duration_ms: 500,
        });
        let finished = recorder.take_finished();
        assert_eq!(finished.len(), 1);
        assert_eq!(finished[0].uri, "spotify:track:a");
        assert!(recorder.take_finished().is_empty());
    }

    #[test]
    fn a_kept_wave_reads_back_and_fills_only_gaps() {
        let mut kept = Wave::new("spotify:track:a", 300).unwrap();
        kept.bins[0] = Bin {
            peak: 9,
            low: 1,
            mid: 2,
            high: 3,
        };
        kept.bins[1] = Bin {
            peak: 7,
            ..Bin::default()
        };
        let read = Wave::from_bytes("spotify:track:a", &kept.to_bytes()).unwrap();
        assert_eq!(read, kept);
        let mut playing = Wave::new("spotify:track:a", 300).unwrap();
        playing.bins[1] = Bin {
            peak: 50,
            ..Bin::default()
        };
        assert!(playing.fill_from(&read));
        assert_eq!(playing.bins[0].peak, 9);
        assert_eq!(playing.bins[1].peak, 50);
        assert!(!playing.fill_from(&Wave::new("spotify:track:a", 900).unwrap()));
        assert!(!playing.fill_from(&Wave::new("spotify:track:b", 300).unwrap()));
        assert!(Wave::from_bytes("spotify:track:a", b"SWF1\x2c\x01\0\0").is_none());
    }

    #[test]
    fn storing_joins_what_was_kept() {
        let dir = std::env::temp_dir().join(format!("sirensong-wave-{}", std::process::id()));
        let mut first = Wave::new("spotify:track:a", 200).unwrap();
        first.bins[0].peak = 5;
        store(&dir, &first, None).unwrap();
        let mut second = Wave::new("spotify:track:a", 200).unwrap();
        second.bins[1].peak = 6;
        store(&dir, &second, None).unwrap();
        let kept = read(&dir, "spotify:track:a").unwrap();
        assert_eq!((kept.bins[0].peak, kept.bins[1].peak), (5, 6));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_copy_a_few_milliseconds_longer_is_the_same_song() {
        let mut kept = Wave::new("spotify:track:a", 209_000).unwrap();
        kept.bins[0].peak = 5;
        let mut playing = Wave::new("spotify:track:a", 209_012).unwrap();
        assert!(playing.fill_from(&kept));
        assert_eq!(playing.bins[0].peak, 5);
        assert_eq!(playing.bins.len(), 2091);
    }

    #[test]
    fn the_same_song_from_another_album_shows_its_shape() {
        let dir = std::env::temp_dir().join(format!("sirensong-alias-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let song = alias(&["Some Band"], "A Song");
        assert_eq!(song, alias(&[" some band"], "a song "));
        let mut single = Wave::new("spotify:track:single", 180_000).unwrap();
        single.bins[10].peak = 9;
        store(&dir, &single, song.as_deref()).unwrap();
        let album = read_as(&dir, "spotify:track:album", song.as_deref(), 180_400).unwrap();
        assert_eq!(album.uri, "spotify:track:album");
        assert_eq!(album.bins.len(), 1804);
        assert_eq!(album.bins[10].peak, 9);
        assert!(read_as(&dir, "spotify:track:live", song.as_deref(), 240_000).is_none());
        let other = alias(&["Some Band"], "Another Song");
        assert!(read_as(&dir, "spotify:track:album", other.as_deref(), 180_000).is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn past_the_limit_the_longest_unused_go_first() {
        let dir = std::env::temp_dir().join(format!("sirensong-trim-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let now = std::time::SystemTime::now();
        for (index, uri) in ["a", "b", "c"].iter().enumerate() {
            let wave = Wave::new(uri, 1_000).unwrap();
            store(&dir, &wave, None).unwrap();
            std::fs::File::options()
                .write(true)
                .open(file(&dir, uri))
                .unwrap()
                .set_modified(now - std::time::Duration::from_secs(3600 * (3 - index as u64)))
                .unwrap();
        }
        let each = std::fs::metadata(file(&dir, "a")).unwrap().len();
        assert_eq!(trim(&dir, each * 3), 0, "nothing goes while it fits");
        assert_eq!(trim(&dir, each * 2), each);
        assert!(!file(&dir, "a").exists(), "the longest unused went");
        assert!(file(&dir, "b").exists() && file(&dir, "c").exists());
        assert_eq!(clear(&dir).unwrap(), each * 2);
        assert!(read(&dir, "c").is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
