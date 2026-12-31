//! Lyrics edited by hand (round 184), kept on this computer only.
//!
//! An edit is a file of its own a song, in the state folder's
//! `lyrics-edits/`, apart from the lyrics cache: the cache never writes
//! there and nothing here writes to the cache. Each file is plain JSON: the
//! lyrics as they were fetched (where from, and when), the lines as edited,
//! each line saying which original line it came from, and when it last
//! changed. That is enough to send a change somewhere later, as a whole-text
//! difference; nothing here sends anything.
//!
//! A line's time is kept as it was typed. One that can't be right (not a
//! time, past the song's end, out of order with the lines around it) is
//! kept and marked, never changed, and the line is passed over when the
//! song is followed until it is fixed.

use std::collections::{HashMap, HashSet};
use std::io::Read as _;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use sha1::{Digest, Sha1};

use crate::lyrics::{Line, Lyrics, Source};

/// The form of the files written here. A file of a later form is left
/// alone and not read, and its song can't be edited in this run.
pub const FORMAT: u32 = 1;
/// The largest file read or written: far more than the words of any song.
const MAX_FILE: u64 = 4 << 20;
/// How many steps Undo can go back in a song.
const MAX_STEPS: usize = 2_000;

/// The lyrics an edit was made from.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Original {
    pub source: Source,
    /// When they were fetched, in seconds since 1970.
    pub fetched_at: i64,
    /// `None` when there were none.
    pub lyrics: Option<Lyrics>,
}

/// A line as edited.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct EditLine {
    /// The time as typed; empty for none.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub time: String,
    pub text: String,
    /// Which line of the original it came from; `None` for a new line.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from: Option<usize>,
}

/// One song's edit, as kept on disk.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Record {
    pub format: u32,
    /// The song: its Spotify URI, or a local file's `spotify:local:` URI.
    pub uri: String,
    /// The song's length when it was edited, for times past its end.
    pub duration_ms: u32,
    pub original: Original,
    /// The lines as edited; `None` when the original is shown (never
    /// edited, or put back with Reset).
    pub lines: Option<Vec<EditLine>>,
    /// When the lines last changed, in seconds since 1970.
    pub changed_at: i64,
}

impl Record {
    pub fn new(uri: &str, duration_ms: u32, original: Original) -> Self {
        Self {
            format: FORMAT,
            uri: uri.to_owned(),
            duration_ms,
            original,
            lines: None,
            changed_at: 0,
        }
    }

    /// The original's lines, as the editor starts from them: one empty
    /// line when there are none.
    pub fn original_lines(&self) -> Vec<EditLine> {
        let lines: Vec<EditLine> = self
            .original
            .lyrics
            .iter()
            .flat_map(|lyrics| lyrics.lines.iter().enumerate())
            .map(|(index, line)| EditLine {
                time: line.at_ms.map(format_time).unwrap_or_default(),
                text: line.text.clone(),
                from: Some(index),
            })
            .collect();
        if lines.is_empty() {
            vec![EditLine::default()]
        } else {
            lines
        }
    }

    /// The lines on show: the edit's, or the original's.
    pub fn shown_lines(&self) -> Vec<EditLine> {
        self.lines.clone().unwrap_or_else(|| self.original_lines())
    }

    fn original_line(&self, index: usize) -> Option<&Line> {
        self.original.lyrics.as_ref()?.lines.get(index)
    }

    /// Whether `line` differs from the original line it came from: its
    /// words or its time. A new line always does.
    pub fn line_edited(&self, line: &EditLine) -> bool {
        let Some(original) = line.from.and_then(|index| self.original_line(index)) else {
            return true;
        };
        original.text != line.text || original.at_ms != parse_time(&line.time)
    }

    /// Whether the lyrics on show are an edit: lines added, taken away or
    /// changed.
    pub fn is_edited(&self) -> bool {
        let Some(lines) = &self.lines else {
            return false;
        };
        let count = self
            .original
            .lyrics
            .as_ref()
            .map_or(0, |lyrics| lyrics.lines.len());
        if lines.len() != count {
            // One empty line is how lyrics are added: not an edit yet.
            return !(count == 0 && lines.iter().all(|line| line.text.trim().is_empty()));
        }
        lines
            .iter()
            .enumerate()
            .any(|(index, line)| line.from != Some(index) || self.line_edited(line))
    }

    /// The lyrics the app shows and follows: the edit's when there is one,
    /// else the original. See [`lyrics_of`].
    pub fn lyrics(&self) -> Option<Lyrics> {
        match &self.lines {
            Some(lines) if self.is_edited() => self.lyrics_of(lines),
            _ => self.original.lyrics.clone(),
        }
    }

    /// Lyrics from edited `lines`. `None` when no line has words. Timed when
    /// any line has a good time ([`check_times`]): a line without one (none
    /// typed, or a bad one) is shown with no time, so it is never lit and
    /// the timed line before it stays lit ([`Lyrics::active_line`]); it is
    /// never given the song's end. A line unchanged keeps the original's
    /// word times.
    pub fn lyrics_of(&self, lines: &[EditLine]) -> Option<Lyrics> {
        if lines.iter().all(|line| line.text.trim().is_empty()) {
            return None;
        }
        let checks = check_times(lines, self.duration_ms);
        let synced = checks.iter().any(|check| check.good().is_some());
        let lines = lines
            .iter()
            .zip(&checks)
            .map(|(line, check)| {
                let good = check.good();
                let words = match (good, line.from.and_then(|from| self.original_line(from))) {
                    (Some(_), Some(original)) if !self.line_edited(line) => original.words.clone(),
                    _ => Vec::new(),
                };
                Line {
                    at_ms: good,
                    text: line.text.clone(),
                    words,
                }
            })
            .collect();
        Some(Lyrics {
            lines,
            synced,
            instrumental: false,
        })
    }
}

// ---- times ------------------------------------------------------------------

/// Puts `next` after `text` as one line, a space between their words (the
/// one Enter took away), and says where `next` begins.
fn join(text: &mut String, next: &str) -> usize {
    if !text.is_empty()
        && !next.is_empty()
        && !text.ends_with(char::is_whitespace)
        && !next.starts_with(char::is_whitespace)
    {
        text.push(' ');
    }
    let char = text.chars().count();
    text.push_str(next);
    char
}

/// Reads a time as a person may type it: `1:23`, `1:23.45`, `83.4`, `83`,
/// `1:02:03.5`, a comma for the point, LRC's brackets around it. Seconds
/// past 59 are not a time once minutes are given; neither are minutes past
/// 59 once hours are. `None` for anything else, an empty box included.
pub fn parse_time(text: &str) -> Option<u32> {
    let text = text.trim();
    let text = text
        .strip_prefix('[')
        .and_then(|inner| inner.strip_suffix(']'))
        .unwrap_or(text)
        .trim();
    if text.is_empty() {
        return None;
    }
    let text = text.replace(',', ".");
    let parts: Vec<&str> = text.split(':').collect();
    if parts.len() > 3 {
        return None;
    }
    let (whole, fraction) = match parts[parts.len() - 1].split_once('.') {
        Some((whole, fraction)) => (whole, Some(fraction)),
        None => (parts[parts.len() - 1], None),
    };
    let number = |digits: &str| -> Option<u64> {
        (!digits.is_empty() && digits.bytes().all(|byte| byte.is_ascii_digit()))
            .then(|| digits.parse().ok())
            .flatten()
    };
    let seconds = number(whole)?;
    let fraction_ms = match fraction {
        None => 0,
        Some(digits) => {
            number(digits)?;
            let first: String = digits.chars().take(3).collect();
            number(&first)? * 10u64.pow(3 - first.len() as u32)
        }
    };
    let mut total_seconds = seconds;
    if parts.len() >= 2 {
        if seconds > 59 {
            return None;
        }
        let minutes = number(parts[parts.len() - 2])?;
        if parts.len() == 3 {
            if minutes > 59 {
                return None;
            }
            let hours = number(parts[0])?;
            total_seconds += hours.checked_mul(3_600)?;
        }
        total_seconds += minutes.checked_mul(60)?;
    }
    let ms = total_seconds.checked_mul(1_000)?.checked_add(fraction_ms)?;
    u32::try_from(ms).ok()
}

/// A time as the editor shows it: `1:23.45`, hundredths of a second unless
/// it has thousandths, hours only for a time past one.
pub fn format_time(ms: u32) -> String {
    let hours = ms / 3_600_000;
    let minutes = ms / 60_000 % 60;
    let seconds = ms / 1_000 % 60;
    let fraction = ms % 1_000;
    let fraction = if fraction.is_multiple_of(10) {
        format!("{:02}", fraction / 10)
    } else {
        format!("{fraction:03}")
    };
    if hours > 0 {
        format!("{hours}:{minutes:02}:{seconds:02}.{fraction}")
    } else {
        format!("{minutes}:{seconds:02}.{fraction}")
    }
}

/// Why a typed time can't be right.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Problem {
    NotATime,
    PastTheEnd,
    BeforeAbove,
    AfterBelow,
}

/// What a line's time box holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TimeCheck {
    Empty,
    Good(u32),
    Bad(Problem),
}

impl TimeCheck {
    pub fn good(&self) -> Option<u32> {
        match self {
            TimeCheck::Good(at) => Some(*at),
            _ => None,
        }
    }
}

/// Each line's time, checked. Times past the song's end (when its length
/// is known) and words that aren't a time are bad. Of the rest, the most
/// lines that run in order are good, the earliest such run when there are
/// several; each other one is before the line above or after the line
/// below, whichever of the good lines around it it disagrees with.
pub fn check_times(lines: &[EditLine], duration_ms: u32) -> Vec<TimeCheck> {
    let mut checks: Vec<TimeCheck> = lines
        .iter()
        .map(|line| {
            if line.time.trim().is_empty() {
                return TimeCheck::Empty;
            }
            match parse_time(&line.time) {
                None => TimeCheck::Bad(Problem::NotATime),
                Some(at) if duration_ms > 0 && at > duration_ms => {
                    TimeCheck::Bad(Problem::PastTheEnd)
                }
                Some(at) => TimeCheck::Good(at),
            }
        })
        .collect();
    let timed: Vec<(usize, u32)> = checks
        .iter()
        .enumerate()
        .filter_map(|(index, check)| check.good().map(|at| (index, at)))
        .collect();
    // The longest run in order starting at each timed line, from the end.
    let mut longest = vec![1usize; timed.len()];
    for i in (0..timed.len()).rev() {
        for j in i + 1..timed.len() {
            if timed[j].1 >= timed[i].1 {
                longest[i] = longest[i].max(longest[j] + 1);
            }
        }
    }
    let mut kept = vec![false; timed.len()];
    let mut want = longest.iter().copied().max().unwrap_or(0);
    let mut floor = 0;
    for i in 0..timed.len() {
        if want > 0 && longest[i] == want && timed[i].1 >= floor {
            kept[i] = true;
            floor = timed[i].1;
            want -= 1;
        }
    }
    for (i, (index, at)) in timed.iter().enumerate() {
        if kept[i] {
            continue;
        }
        let above = (0..i).rev().find(|&k| kept[k]).map(|k| timed[k].1);
        checks[*index] = TimeCheck::Bad(if above.is_some_and(|above| *at < above) {
            Problem::BeforeAbove
        } else {
            Problem::AfterBelow
        });
    }
    checks
}

/// A time halfway between two, to the hundredth of a second.
fn halfway(from: u32, to: u32) -> u32 {
    let middle = from + (to - from) / 2;
    middle - middle % 10
}

// ---- the disk -----------------------------------------------------------------

/// The name a song's edit is kept under: a Spotify song by its URI (its
/// id), a local file by the key local files are known by.
pub fn key(uri: &str) -> String {
    let local = crate::app::local_file_key(uri);
    if local.is_empty() {
        uri.to_owned()
    } else {
        local
    }
}

/// Where `uri`'s edit is kept in the folder of edits `dir`.
pub fn path_in(dir: &Path, uri: &str) -> PathBuf {
    let digest = Sha1::digest(key(uri).as_bytes());
    let name: String = digest.iter().map(|byte| format!("{byte:02x}")).collect();
    dir.join(format!("{name}.json"))
}

/// `uri`'s edit in `dir`, only looked at: a file that can't be read is
/// left as it is, never put aside (round 186, for what is known of a
/// song's lyrics).
pub fn peek(dir: &Path, uri: &str) -> Option<Record> {
    let file = std::fs::File::open(path_in(dir, uri)).ok()?;
    let mut bytes = Vec::new();
    file.take(MAX_FILE + 1).read_to_end(&mut bytes).ok()?;
    if bytes.len() as u64 > MAX_FILE {
        return None;
    }
    let record = serde_json::from_slice::<Record>(&bytes).ok()?;
    (record.format <= FORMAT && key(&record.uri) == key(uri)).then_some(record)
}

/// The edits on this computer, read when a song's lyrics are wanted, and
/// those saved in this run, which win over a file a write may not have
/// reached yet.
pub struct Store {
    dir: PathBuf,
    saved: HashMap<String, Record>,
    /// Songs whose file is there but couldn't be read (not opened, not
    /// read through, or of a later form): they can't be edited in this
    /// run, so their file is never written over.
    read_only: HashSet<String>,
}

impl Store {
    pub fn new(dir: PathBuf) -> Self {
        Self {
            dir,
            saved: HashMap::new(),
            read_only: HashSet::new(),
        }
    }

    /// Where `uri`'s edit is kept.
    pub fn path(&self, uri: &str) -> PathBuf {
        path_in(&self.dir, uri)
    }

    /// `uri`'s edit, if there is one. A file that is there but can't be
    /// read makes the song read only for this run.
    pub fn load(&mut self, uri: &str) -> Option<Record> {
        let wanted = key(uri);
        if let Some(record) = self.saved.get(&wanted) {
            return Some(record.clone());
        }
        match read(&self.path(uri)) {
            Read::Missing => None,
            Read::Kept(record) if key(&record.uri) == wanted => Some(record),
            // Another song's file under this name: never written over.
            Read::Kept(_) | Read::Unreadable => {
                if self.read_only.insert(wanted) {
                    log::warn!(
                        "an edit of lyrics couldn't be read; the song can't be edited until the app starts again"
                    );
                }
                None
            }
        }
    }

    /// Whether `uri`'s edit can be written: its file, if there is one, was
    /// read.
    pub fn writable(&self, uri: &str) -> bool {
        !self.read_only.contains(&key(uri))
    }

    /// Keeps `record` as saved and gives the file and the bytes to write;
    /// `None` when it can't be written: its song is read only, or it is
    /// larger than [`MAX_FILE`]. Lines that change nothing are kept as
    /// none, so the original is shown and fetched lyrics can replace it.
    pub fn save(&mut self, record: &Record) -> Option<(PathBuf, Vec<u8>)> {
        if !self.writable(&record.uri) {
            log::warn!("an edit of lyrics wasn't kept: its file couldn't be read");
            return None;
        }
        let bytes = kept_bytes(record);
        if bytes.len() as u64 > MAX_FILE {
            log::warn!(
                "an edit of lyrics wasn't kept: {} bytes is more than {MAX_FILE}",
                bytes.len()
            );
            return None;
        }
        let mut record = record.clone();
        if !record.is_edited() {
            record.lines = None;
        }
        let path = self.path(&record.uri);
        self.saved.insert(key(&record.uri), record);
        Some((path, bytes))
    }
}

/// The bytes [`Store::save`] writes for `record`: no lines when they
/// change nothing.
fn kept_bytes(record: &Record) -> Vec<u8> {
    if record.is_edited() {
        serde_json::to_vec_pretty(record).unwrap_or_default()
    } else {
        let mut record = record.clone();
        record.lines = None;
        serde_json::to_vec_pretty(&record).unwrap_or_default()
    }
}

/// What reading an edit file found.
#[derive(Debug)]
pub enum Read {
    /// There is no file.
    Missing,
    Kept(Record),
    /// A file is there, but it couldn't be opened or read through, or it is
    /// of a later form: it is left as it is.
    Unreadable,
}

/// Reads an edit file, at most [`MAX_FILE`] of it. See [`read`].
pub fn read_record(path: &Path) -> Option<Record> {
    match read(path) {
        Read::Kept(record) => Some(record),
        Read::Missing | Read::Unreadable => None,
    }
}

/// Reads an edit file, at most [`MAX_FILE`] of it. Only a file read through
/// that isn't an edit (or is larger than one can be) is put aside
/// (`.broken`); one that couldn't be opened or read, which may be for a
/// moment, and one of a later form are left alone.
pub fn read(path: &Path) -> Read {
    let file = match std::fs::File::open(path) {
        Ok(file) => file,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Read::Missing,
        Err(error) => {
            log::warn!("couldn't open an edit of lyrics: {}", error.kind());
            return Read::Unreadable;
        }
    };
    let mut bytes = Vec::new();
    if let Err(error) = file.take(MAX_FILE + 1).read_to_end(&mut bytes) {
        log::warn!("couldn't read an edit of lyrics: {}", error.kind());
        return Read::Unreadable;
    }
    if bytes.len() as u64 > MAX_FILE {
        set_aside(path);
        return Read::Missing;
    }
    #[derive(Deserialize)]
    struct Form {
        format: u32,
    }
    match serde_json::from_slice::<Form>(&bytes) {
        Ok(form) if form.format > FORMAT => return Read::Unreadable,
        Ok(_) => {}
        Err(_) => {
            set_aside(path);
            return Read::Missing;
        }
    }
    match serde_json::from_slice::<Record>(&bytes) {
        Ok(record) => Read::Kept(record),
        Err(_) => {
            set_aside(path);
            Read::Missing
        }
    }
}

fn set_aside(path: &Path) {
    log::warn!("an edit of lyrics couldn't be read; it is kept aside");
    let mut aside = path.as_os_str().to_owned();
    aside.push(".broken");
    let _ = std::fs::rename(path, aside);
}

// ---- editing ------------------------------------------------------------------

/// Which box of a line.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Field {
    Time,
    Text,
}

/// Where the caret is: a line, its box, and a character in it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Caret {
    pub line: usize,
    pub field: Field,
    pub char: usize,
}

/// What a step runs together with, so Undo goes back over it at once: the
/// keys typed into one box, one drag of the seek bar's marker, or one run
/// of Tap timing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Merge {
    Typing(usize, Field),
    Drag(u64),
    Taps(u64),
}

/// How far short of the lines either side a moved time stops, so it never
/// passes them.
pub const NEIGHBOUR_GAP_MS: u32 = 100;
/// A nudge's step, and with Shift a fine one.
pub const NUDGE_MS: i64 = 100;
pub const FINE_NUDGE_MS: i64 = 10;

/// A run of Tap timing: each tap gives the next line the song's position
/// and moves on to the line after.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tapping {
    /// The line the next tap times; past the last once all are.
    pub next: usize,
    /// This run, whose taps are one step.
    run: u64,
    /// The taps of this run, each a line and the time it had before, for
    /// stepping back.
    taps: Vec<(usize, String)>,
}

#[derive(Clone, Debug)]
struct Snapshot {
    lines: Option<Vec<EditLine>>,
    caret: Option<Caret>,
}

/// A song's edit while it is on show: what is kept, the steps Undo and
/// Redo go through for as long as the song is on show, and the editor's
/// state.
#[derive(Clone, Debug)]
pub struct Session {
    pub record: Record,
    undo: Vec<Snapshot>,
    redo: Vec<Snapshot>,
    /// What the last step runs together with: the box being typed in, a
    /// drag, a tap run.
    merge: Option<Merge>,
    /// Numbers drags and tap runs, so each is a step of its own.
    runs: u64,
    /// The editor is open.
    pub editing: bool,
    /// The original is on show, read only.
    pub show_original: bool,
    /// Reset is waiting to be confirmed.
    pub confirm_reset: bool,
    /// Where the caret is, as the editor last saw it, or where an edit
    /// that added or took away lines moved it: the line the caret leaves
    /// next ([`Session::left`]).
    pub caret: Option<Caret>,
    /// Where the editor puts the caret on its next frame.
    pub place: Option<Caret>,
    /// The line chosen: the one whose box had the caret last, kept when
    /// the caret leaves for the seek bar (round 185). Its time is the seek
    /// bar's marker, the nudges' and the time box menu's.
    pub chosen: Option<usize>,
    /// Tap timing is on.
    pub tapping: Option<Tapping>,
    /// Shift all is waiting for its amount, from this line on.
    pub shift_from: Option<usize>,
    /// A drag of the seek bar's marker moved a time that is not kept yet:
    /// it is kept when the marker is let go, or when the drag ends any
    /// other way ([`crate::app::App::keep_lyrics_drag`]).
    pub unsaved: bool,
}

impl Session {
    pub fn new(record: Record) -> Self {
        Self {
            record,
            undo: Vec::new(),
            redo: Vec::new(),
            merge: None,
            runs: 0,
            editing: false,
            show_original: false,
            confirm_reset: false,
            caret: None,
            place: None,
            chosen: None,
            tapping: None,
            shift_from: None,
            unsaved: false,
        }
    }

    pub fn uri(&self) -> &str {
        &self.record.uri
    }

    /// Whether the lyrics shown are this edit's rather than fetched ones:
    /// an edit that changes nothing leaves them to be fetched.
    pub fn wins(&self) -> bool {
        self.record.is_edited()
    }

    /// The lyrics were fetched again, or are begun from what is shown: the
    /// original of an edit that changes nothing ([`Session::wins`] is
    /// false). Its lines are let go, as the same as the old original they
    /// would differ from the new one and become an edit no one made; and
    /// with a different original, so are Undo's steps, made over the old.
    pub fn replace_original(&mut self, original: Original) {
        if self.wins() {
            return;
        }
        if self.record.original.lyrics != original.lyrics {
            self.undo.clear();
            self.redo.clear();
            self.merge = None;
            self.place = None;
            self.caret = None;
            self.chosen = None;
            self.tapping = None;
            self.shift_from = None;
        }
        self.record.original = original;
        self.record.lines = None;
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    fn snapshot(&self) -> Snapshot {
        Snapshot {
            lines: self.record.lines.clone(),
            caret: self.caret,
        }
    }

    /// Starts a step Undo goes back over: keys typed into the same box run
    /// together, as do the moves of one drag and the taps of one run.
    fn step(&mut self, merge: Option<Merge>) {
        if merge.is_none() || merge != self.merge {
            self.undo.push(self.snapshot());
            if self.undo.len() > MAX_STEPS {
                self.undo.remove(0);
            }
        }
        self.merge = merge;
        self.redo.clear();
    }

    fn lines_mut(&mut self) -> &mut Vec<EditLine> {
        if self.record.lines.is_none() {
            self.record.lines = Some(self.record.original_lines());
        }
        self.record.lines.as_mut().expect("just set")
    }

    /// Sets line `index`'s time box to `time`, as typed.
    pub fn set_time(&mut self, index: usize, time: &str) -> bool {
        let lines = self.record.shown_lines();
        if lines.get(index).is_none_or(|line| line.time == time) {
            return false;
        }
        self.step(Some(Merge::Typing(index, Field::Time)));
        self.lines_mut()[index].time = time.trim_matches(['\n', '\r']).to_owned();
        true
    }

    /// Sets line `index`'s words to `text`, the caret at `caret` in it. A
    /// line break in it splits the line there (Enter); several (a pasted
    /// text) make a line of each, blank ones left out. Enter at the start
    /// of a line puts an empty line above it. The line after a split gets a
    /// time halfway to the next line when both around it have good times.
    pub fn set_text(&mut self, index: usize, text: &str, caret: usize) -> bool {
        let lines = self.record.shown_lines();
        let Some(line) = lines.get(index) else {
            return false;
        };
        if line.text == text {
            return false;
        }
        let text = text.replace("\r\n", "\n").replace(['\r'], "\n").replace('\t', " ");
        if !text.contains('\n') {
            self.step(Some(Merge::Typing(index, Field::Text)));
            self.lines_mut()[index].text = text;
            return true;
        }
        self.step(None);
        let pieces: Vec<&str> = text.split('\n').collect();
        if pieces.len() == 2 {
            let (before, after) = (pieces[0].trim_end(), pieces[1].trim_start());
            if before.is_empty() && !after.is_empty() {
                let current = &mut self.lines_mut()[index];
                current.text = after.to_owned();
                self.lines_mut().insert(index, EditLine::default());
                self.place = Some(Caret {
                    line: index + 1,
                    field: Field::Text,
                    char: 0,
                });
                self.caret = self.place;
                return true;
            }
            let checks = check_times(&lines, self.record.duration_ms);
            let time = match (
                checks[index].good(),
                checks.get(index + 1).and_then(TimeCheck::good),
            ) {
                (Some(from), Some(to)) => format_time(halfway(from, to)),
                _ => String::new(),
            };
            // The caret stays where it was in the words that moved down:
            // at their start after Enter, after them after a paste.
            let leading = pieces[1].chars().count() - after.chars().count();
            let char = caret
                .saturating_sub(pieces[0].chars().count() + 1)
                .saturating_sub(leading)
                .min(after.chars().count());
            self.lines_mut()[index].text = before.to_owned();
            self.lines_mut().insert(
                index + 1,
                EditLine {
                    time,
                    text: after.to_owned(),
                    from: None,
                },
            );
            self.place = Some(Caret {
                line: index + 1,
                field: Field::Text,
                char,
            });
            self.caret = self.place;
            return true;
        }
        // A pasted text: a line of each piece, blank ones left out, the
        // caret after the last piece pasted.
        let mut seen = 0;
        let mut caret_piece = (pieces.len() - 1, usize::MAX);
        for (number, piece) in pieces.iter().enumerate() {
            let length = piece.chars().count();
            if caret <= seen + length {
                caret_piece = (number, caret - seen);
                break;
            }
            seen += length + 1;
        }
        let mut kept: Vec<String> = Vec::new();
        let mut caret_at = (0, 0);
        for (number, piece) in pieces.iter().enumerate() {
            let trimmed = piece.trim();
            if trimmed.is_empty() {
                if number == caret_piece.0 {
                    caret_at = (kept.len().saturating_sub(1), usize::MAX);
                }
                continue;
            }
            if number == caret_piece.0 {
                let leading = piece.chars().count() - piece.trim_start().chars().count();
                caret_at = (kept.len(), caret_piece.1.saturating_sub(leading));
            }
            kept.push(trimmed.to_owned());
        }
        if kept.is_empty() {
            kept.push(String::new());
        }
        let count = kept.len();
        let mut kept = kept.into_iter();
        self.lines_mut()[index].text = kept.next().unwrap_or_default();
        for (offset, piece) in kept.enumerate() {
            self.lines_mut().insert(
                index + 1 + offset,
                EditLine {
                    time: String::new(),
                    text: piece,
                    from: None,
                },
            );
        }
        let line = index + caret_at.0.min(count - 1);
        let length = self.lines_mut()[line].text.chars().count();
        self.place = Some(Caret {
            line,
            field: Field::Text,
            char: caret_at.1.min(length),
        });
        self.caret = self.place;
        true
    }

    /// Backspace at the start of line `index`: it joins the line above, the
    /// caret where they meet.
    pub fn join_above(&mut self, index: usize) -> bool {
        if index == 0 || index >= self.record.shown_lines().len() {
            return false;
        }
        self.step(None);
        let lines = self.lines_mut();
        let line = lines.remove(index);
        let above = &mut lines[index - 1];
        let char = join(&mut above.text, &line.text);
        self.place = Some(Caret {
            line: index - 1,
            field: Field::Text,
            char,
        });
        // The line the caret was in is gone into the one above: it is not
        // left, and the line now under its number was never visited.
        self.caret = self.place;
        true
    }

    /// Delete at the end of line `index`: the line below joins it.
    pub fn join_below(&mut self, index: usize) -> bool {
        if index + 1 >= self.record.shown_lines().len() {
            return false;
        }
        self.step(None);
        let lines = self.lines_mut();
        let below = lines.remove(index + 1);
        let char = join(&mut lines[index].text, &below.text);
        self.place = Some(Caret {
            line: index,
            field: Field::Text,
            char,
        });
        self.caret = self.place;
        true
    }

    /// A new empty line at the end, the caret in it.
    pub fn add_line(&mut self) -> bool {
        self.step(None);
        let lines = self.lines_mut();
        lines.push(EditLine::default());
        let line = lines.len() - 1;
        self.place = Some(Caret {
            line,
            field: Field::Text,
            char: 0,
        });
        true
    }

    /// The caret left line `index`: emptied (or new and never written in),
    /// it goes, unless it is the only line. It is part of the step that
    /// emptied it, so Undo brings it back with its words.
    pub fn left(&mut self, index: usize) -> bool {
        let lines = self.record.shown_lines();
        let Some(line) = lines.get(index) else {
            return false;
        };
        if lines.len() < 2 || !line.text.trim().is_empty() || !self.record.line_edited(line) {
            return false;
        }
        self.lines_mut().remove(index);
        self.merge = None;
        // The chosen line and the line to tap follow the lines that moved
        // up; the chosen line itself is gone, and nothing is chosen.
        self.chosen = match self.chosen {
            Some(chosen) if chosen == index => None,
            Some(chosen) if chosen > index => Some(chosen - 1),
            chosen => chosen,
        };
        let count = self.record.shown_lines().len();
        if let Some(tapping) = self.tapping.as_mut() {
            if tapping.next > index {
                tapping.next -= 1;
            }
            tapping.next = tapping.next.min(count);
            // A tap of the line that went has nothing to take back.
            tapping.taps.retain(|(line, _)| *line != index);
            for (line, _) in &mut tapping.taps {
                if *line > index {
                    *line -= 1;
                }
            }
        }
        true
    }

    /// Reset: the original back, as one step Undo can take back.
    pub fn reset(&mut self) -> bool {
        self.confirm_reset = false;
        if self.record.lines.is_none() {
            return false;
        }
        self.step(None);
        self.record.lines = None;
        self.place = None;
        self.caret = None;
        // A tap run's steps were taken over lines that are gone: Reset ends
        // the run, as Undo does, and Shift all waiting.
        self.tapping = None;
        self.shift_from = None;
        let count = self.record.shown_lines().len();
        self.chosen = self.chosen.filter(|line| *line < count);
        true
    }

    pub fn undo(&mut self) -> bool {
        let Some(snapshot) = self.undo.pop() else {
            return false;
        };
        self.redo.push(self.snapshot());
        self.restore(snapshot);
        true
    }

    pub fn redo(&mut self) -> bool {
        let Some(snapshot) = self.redo.pop() else {
            return false;
        };
        self.undo.push(self.snapshot());
        self.restore(snapshot);
        true
    }

    fn restore(&mut self, snapshot: Snapshot) {
        self.record.lines = snapshot.lines;
        self.merge = None;
        let count = self.record.shown_lines().len();
        self.place = snapshot.caret.filter(|caret| caret.line < count);
        // Lines may have come or gone: the caret is where it is put back.
        self.caret = self.place;
        // A tap run's steps are gone with it: Undo ends the run.
        self.tapping = None;
        self.shift_from = None;
        self.chosen = self.chosen.filter(|line| *line < count);
    }

    // ---- timing (round 185) -------------------------------------------------

    /// Line `index`'s time, when it is good ([`check_times`]).
    pub fn good_time(&self, index: usize) -> Option<u32> {
        let lines = self.record.shown_lines();
        check_times(&lines, self.record.duration_ms)
            .get(index)
            .and_then(TimeCheck::good)
    }

    /// Where line `index`'s time may be moved by the marker, a nudge or Set
    /// to now: from [`NEIGHBOUR_GAP_MS`] after the good time of the line
    /// above to as much before the good time of the line below, and within
    /// the song (0 to its length, when that is known). Its own good time is
    /// always inside, so moving never pushes it. `None` past the last line.
    /// Also, for the seek bar, the good times above and below.
    pub fn time_range(&self, index: usize) -> Option<TimeRange> {
        let lines = self.record.shown_lines();
        if index >= lines.len() {
            return None;
        }
        let checks = check_times(&lines, self.record.duration_ms);
        let above = checks[..index].iter().rev().find_map(TimeCheck::good);
        let below = checks[index + 1..].iter().find_map(TimeCheck::good);
        let end = match self.record.duration_ms {
            0 => u32::MAX,
            duration => duration,
        };
        let mut from = above.map_or(0, |above| above.saturating_add(NEIGHBOUR_GAP_MS).min(end));
        let mut to = below.map_or(end, |below| below.saturating_sub(NEIGHBOUR_GAP_MS).min(end));
        if let Some(own) = checks[index].good() {
            from = from.min(own);
            to = to.max(own);
        }
        // Lines above and below closer than two gaps leave no room between
        // them: the middle is all there is.
        if from > to {
            let middle = halfway(to, from);
            (from, to) = (middle, middle);
        }
        Some(TimeRange {
            from,
            to,
            above,
            below,
        })
    }

    /// A new number for a drag of the seek bar's marker: the moves made
    /// with it are one step.
    pub fn begin_drag(&mut self) -> u64 {
        self.runs += 1;
        self.runs
    }

    /// Moves line `index`'s time to `ms`, kept inside [`Session::time_range`]
    /// and to the hundredth: one step, or part of drag `drag`'s. Says the
    /// time it got, `None` when nothing changed.
    pub fn move_time(&mut self, index: usize, ms: u32, drag: Option<u64>) -> Option<u32> {
        let range = self.time_range(index)?;
        let ms = range.clamp(round_to_hundredth(ms));
        let time = format_time(ms);
        if self.record.shown_lines()[index].time == time {
            return None;
        }
        self.step(drag.map(Merge::Drag));
        self.lines_mut()[index].time = time;
        self.unsaved |= drag.is_some();
        Some(ms)
    }

    /// Nudges line `index`'s good time by `by_ms`, inside its range: one
    /// step each.
    pub fn nudge(&mut self, index: usize, by_ms: i64) -> bool {
        let Some(at) = self.good_time(index) else {
            return false;
        };
        let to = (i64::from(at) + by_ms).clamp(0, i64::from(u32::MAX)) as u32;
        let Some(range) = self.time_range(index) else {
            return false;
        };
        let to = range.clamp(to);
        let time = format_time(to);
        if self.record.shown_lines()[index].time == time {
            return false;
        }
        self.step(None);
        self.lines_mut()[index].time = time;
        true
    }

    /// Set to now: line `index` starts at `position_ms`, inside its range,
    /// whatever its time was (none, or a bad one).
    pub fn set_to_now(&mut self, index: usize, position_ms: u32) -> bool {
        self.move_time(index, position_ms, None).is_some()
    }

    /// Shift all from here: every line from `index` on that has a time is
    /// moved by `by_ms` together, the lines around them not looked at. It
    /// goes no earlier than the song's start for the earliest of them; a
    /// time past the end stays marked as one. One step.
    pub fn shift_all(&mut self, index: usize, by_ms: i64) -> bool {
        let lines = self.record.shown_lines();
        let times: Vec<(usize, u32)> = lines
            .iter()
            .enumerate()
            .skip(index)
            .filter_map(|(at, line)| parse_time(&line.time).map(|ms| (at, ms)))
            .collect();
        let Some(earliest) = times.iter().map(|(_, ms)| *ms).min() else {
            return false;
        };
        let by_ms = by_ms.max(-i64::from(earliest));
        if by_ms == 0 {
            return false;
        }
        self.step(None);
        let lines = self.lines_mut();
        for (at, ms) in times {
            let moved = (i64::from(ms) + by_ms).clamp(0, i64::from(u32::MAX)) as u32;
            lines[at].time = format_time(moved);
        }
        self.shift_from = None;
        true
    }

    /// Tap timing begins: the chosen line is the next, or the first.
    pub fn start_tapping(&mut self) {
        let count = self.record.shown_lines().len();
        self.runs += 1;
        self.tapping = Some(Tapping {
            next: self.chosen.filter(|line| *line < count).unwrap_or(0),
            run: self.runs,
            taps: Vec::new(),
        });
        self.shift_from = None;
        self.confirm_reset = false;
    }

    pub fn stop_tapping(&mut self) {
        if let Some(tapping) = self.tapping.take() {
            self.chosen = Some(tapping.next.min(self.record.shown_lines().len().saturating_sub(1)));
        }
    }

    /// A tap at `position_ms`: the next line starts there, and the line
    /// after it is next. Nothing while the song isn't playing, nor once
    /// every line is timed. The taps of a run are one step.
    pub fn tap(&mut self, position_ms: u32, playing: bool) -> bool {
        let count = self.record.shown_lines().len();
        let Some(tapping) = self.tapping.as_ref() else {
            return false;
        };
        let (next, run) = (tapping.next, tapping.run);
        if !playing || next >= count {
            return false;
        }
        let before = self.record.shown_lines()[next].time.clone();
        self.step(Some(Merge::Taps(run)));
        self.lines_mut()[next].time = format_time(round_to_hundredth(position_ms));
        if let Some(tapping) = self.tapping.as_mut() {
            tapping.taps.push((next, before));
            tapping.next = next + 1;
        }
        true
    }

    /// Back: the line before the next is next again, and its tap of this
    /// run is taken back. With no tap left in the run, its step goes too.
    pub fn tap_back(&mut self) -> bool {
        let Some(tapping) = self.tapping.as_mut() else {
            return false;
        };
        let Some((line, before)) = tapping.taps.pop() else {
            if tapping.next == 0 {
                return false;
            }
            tapping.next -= 1;
            return true;
        };
        tapping.next = line;
        let emptied = tapping.taps.is_empty();
        let run = tapping.run;
        if emptied && self.merge == Some(Merge::Taps(run)) && let Some(snapshot) = self.undo.pop() {
            // As the run began: nothing to undo.
            self.record.lines = snapshot.lines;
            self.merge = None;
        } else if line < self.record.shown_lines().len() {
            self.lines_mut()[line].time = before;
        }
        true
    }

    /// A double click on line `index` while tapping: it is next.
    pub fn tap_next(&mut self, index: usize) {
        let count = self.record.shown_lines().len();
        if let Some(tapping) = self.tapping.as_mut()
            && index < count
        {
            tapping.next = index;
        }
    }

    // ---- .lrc (round 186) ---------------------------------------------------

    /// Whether the edit, with `lines` imported, can be kept: the store
    /// writes no edit file larger than [`MAX_FILE`] ([`Store::save`]), and
    /// lyrics shown but never kept would be lost without a word.
    pub fn fits(&self, lines: &[EditLine]) -> bool {
        let mut record = self.record.clone();
        record.lines = Some(self.with_origins(lines.to_vec()));
        kept_bytes(&record).len() as u64 <= MAX_FILE
    }

    /// Lines read from a file ([`crate::lrc::parse`]) take the place of the
    /// lines on show, as one step Undo takes back; the original stays, for
    /// Show original and Reset. A line with the words of an original line
    /// (the next such one, in order) counts as coming from it, so a line
    /// the file left as it was is not marked edited. False, changing
    /// nothing, when there is nothing to read, nothing changes or the edit
    /// would be too large to keep ([`Session::fits`]).
    pub fn import(&mut self, lines: Vec<EditLine>) -> bool {
        if lines.is_empty() {
            return false;
        }
        let lines = self.with_origins(lines);
        if self.record.shown_lines() == lines {
            return false;
        }
        let mut record = self.record.clone();
        record.lines = Some(lines);
        if kept_bytes(&record).len() as u64 > MAX_FILE {
            return false;
        }
        let Some(lines) = record.lines else {
            return false;
        };
        self.step(None);
        self.record.lines = Some(lines);
        self.show_original = false;
        self.confirm_reset = false;
        self.tapping = None;
        self.shift_from = None;
        self.chosen = None;
        self.caret = None;
        self.place = Some(Caret {
            line: 0,
            field: Field::Text,
            char: 0,
        });
        true
    }

    /// `lines`, each line with the words of an original line (the next such
    /// one, in order) marked as coming from it.
    fn with_origins(&self, mut lines: Vec<EditLine>) -> Vec<EditLine> {
        let original = self.record.original_lines();
        let mut next = 0;
        for line in &mut lines {
            line.from = None;
            if let Some(found) = original[next.min(original.len())..]
                .iter()
                .position(|candidate| candidate.from.is_some() && candidate.text == line.text)
            {
                line.from = original[next + found].from;
                next += found + 1;
            }
        }
        lines
    }
}

/// Where a line's time may be moved ([`Session::time_range`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TimeRange {
    pub from: u32,
    pub to: u32,
    /// The good times of the lines above and below.
    pub above: Option<u32>,
    pub below: Option<u32>,
}

impl TimeRange {
    pub fn clamp(&self, ms: u32) -> u32 {
        ms.clamp(self.from, self.to)
    }
}

/// A time to the nearest hundredth of a second, as the editor shows times.
pub fn round_to_hundredth(ms: u32) -> u32 {
    ms.saturating_add(5) / 10 * 10
}

/// An amount for Shift all, as typed: `+0.5`, `-1.2`, `0.25`, `-0:01.5`,
/// in seconds. `None` for anything else, nothing typed included.
pub fn parse_shift(text: &str) -> Option<i64> {
    let text = text.trim().replace('\u{2212}', "-");
    let (sign, rest) = match text.strip_prefix('-') {
        Some(rest) => (-1, rest),
        None => (1, text.strip_prefix('+').unwrap_or(&text)),
    };
    let rest = rest.trim();
    if rest.is_empty() || rest.starts_with(['+', '-']) {
        return None;
    }
    parse_time(rest).map(|ms| sign * i64::from(ms))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(at_ms: u32, text: &str) -> Line {
        Line {
            at_ms: Some(at_ms),
            text: text.to_owned(),
            words: Vec::new(),
        }
    }

    fn original(lines: Vec<Line>, synced: bool) -> Original {
        Original {
            source: Source::Lrclib,
            fetched_at: 1_767_000_000,
            lyrics: Some(Lyrics {
                lines,
                synced,
                instrumental: false,
            }),
        }
    }

    /// Four invented lines, timed.
    fn timed() -> Record {
        Record::new(
            "spotify:track:0000000000000000000001",
            200_000,
            original(
                vec![
                    line(10_000, "Paper boats along the gutter"),
                    line(20_000, "Racing to the drain"),
                    line(30_000, "Every one a little captain"),
                    line(40_000, "Waving at the rain"),
                ],
                true,
            ),
        )
    }

    fn texts(session: &Session) -> Vec<String> {
        session
            .record
            .shown_lines()
            .into_iter()
            .map(|line| line.text)
            .collect()
    }

    #[test]
    fn times_are_read_generously() {
        for (typed, ms) in [
            ("1:23", 83_000),
            ("1:23.45", 83_450),
            ("83.4", 83_400),
            ("83", 83_000),
            ("1:02:03.5", 3_723_500),
            (" 0:05,25 ", 5_250),
            ("[01:23.45]", 83_450),
            ("1:2", 62_000),
            ("1:23.456", 83_456),
            ("0", 0),
        ] {
            assert_eq!(parse_time(typed), Some(ms), "{typed}");
        }
        for typed in ["", "abc", "1:75", "1:", ":5", "1::2", "-3", "1.2.3", "1:60:00", "1:2:3:4"]
        {
            assert_eq!(parse_time(typed), None, "{typed}");
        }
        assert_eq!(format_time(83_450), "1:23.45");
        assert_eq!(format_time(83_456), "1:23.456");
        assert_eq!(format_time(5_000), "0:05.00");
        assert_eq!(format_time(3_723_500), "1:02:03.50");
        for ms in [0, 83_450, 83_456, 3_723_500, 599_990] {
            assert_eq!(parse_time(&format_time(ms)), Some(ms));
        }
    }

    fn times(typed: &[&str]) -> Vec<EditLine> {
        typed
            .iter()
            .map(|time| EditLine {
                time: (*time).to_owned(),
                text: "words".into(),
                from: None,
            })
            .collect()
    }

    #[test]
    fn each_kind_of_impossible_time_is_kept_and_marked() {
        use Problem::*;
        use TimeCheck::*;
        // The drawing's own: 1:2 typed between 1:29.60 and 1:41.05.
        assert_eq!(
            check_times(&times(&["1:23.40", "1:29.60", "1:2", "1:41.05"]), 192_000),
            vec![Good(83_400), Good(89_600), Bad(BeforeAbove), Good(101_050)]
        );
        // A line too late for the lines after it.
        assert_eq!(
            check_times(&times(&["0:10", "2:50", "0:20", "0:30"]), 192_000),
            vec![Good(10_000), Bad(AfterBelow), Good(20_000), Good(30_000)]
        );
        assert_eq!(
            check_times(&times(&["0:10", "soon", "", "4:00"]), 192_000),
            vec![Good(10_000), Bad(NotATime), Empty, Bad(PastTheEnd)]
        );
        // A song of unknown length has no end to be past.
        assert_eq!(check_times(&times(&["4:00"]), 0), vec![Good(240_000)]);
        // Of two that disagree, the later one is wrong.
        assert_eq!(
            check_times(&times(&["0:10", "0:05"]), 0),
            vec![Good(10_000), Bad(BeforeAbove)]
        );
        // The same time twice is fine.
        assert_eq!(
            check_times(&times(&["0:10", "0:10"]), 0),
            vec![Good(10_000), Good(10_000)]
        );
    }

    #[test]
    fn a_bad_time_is_kept_as_typed_and_not_used_to_follow_the_song() {
        let mut session = Session::new(timed());
        assert!(session.set_time(2, "0:5"));
        assert_eq!(session.record.shown_lines()[2].time, "0:5", "never changed");
        let lyrics = session.record.lyrics().unwrap();
        assert!(lyrics.synced);
        // It has no time, so it is passed over.
        assert_eq!(lyrics.lines[2].at_ms, None);
        assert_eq!(lyrics.active_line(25_000), Some(1));
        assert_eq!(lyrics.active_line(35_000), Some(1));
        assert_eq!(lyrics.active_line(41_000), Some(3));
        assert!(session.set_time(2, "0:31.5"));
        let lyrics = session.record.lyrics().unwrap();
        assert_eq!(lyrics.active_line(35_000), Some(2), "fixed, it is followed");
    }

    #[test]
    fn untimed_lyrics_stay_untimed_until_a_line_has_a_time() {
        let mut record = Record::new("spotify:track:x", 100_000, original(vec![], false));
        record.original.lyrics.as_mut().unwrap().lines = vec![
            Line {
                at_ms: None,
                text: "First invented line".into(),
                words: Vec::new(),
            },
            Line {
                at_ms: None,
                text: "Second invented line".into(),
                words: Vec::new(),
            },
        ];
        let mut session = Session::new(record);
        assert!(session.set_text(0, "First invented line, changed", 5));
        let lyrics = session.record.lyrics().unwrap();
        assert!(!lyrics.synced && lyrics.lines.iter().all(|line| line.at_ms.is_none()));
        assert!(session.set_time(0, "0:01"));
        assert!(session.set_time(1, "0:04"));
        let lyrics = session.record.lyrics().unwrap();
        assert!(lyrics.synced);
        assert_eq!(lyrics.active_line(5_000), Some(1));
    }

    #[test]
    fn enter_splits_backspace_and_delete_join_and_undo_redo_walk_them() {
        let mut session = Session::new(timed());
        // Enter after "Paper boats": the new line gets a time halfway.
        assert!(session.set_text(0, "Paper boats\nalong the gutter", 12));
        assert_eq!(
            texts(&session),
            [
                "Paper boats",
                "along the gutter",
                "Racing to the drain",
                "Every one a little captain",
                "Waving at the rain"
            ]
        );
        assert_eq!(session.record.shown_lines()[1].time, "0:15.00");
        assert_eq!(
            session.place,
            Some(Caret {
                line: 1,
                field: Field::Text,
                char: 0
            })
        );
        // Backspace at its start joins it back.
        assert!(session.join_above(1));
        assert_eq!(texts(&session)[0], "Paper boats along the gutter");
        assert_eq!(session.place.unwrap().char, 12);
        // Delete at the end of line 1 brings line 2 up.
        assert!(session.join_below(1));
        assert_eq!(
            texts(&session)[1],
            "Racing to the drain Every one a little captain"
        );
        assert!(session.undo() && session.undo() && session.undo());
        assert_eq!(session.record.lines, None, "back to the original");
        assert!(!session.record.is_edited());
        assert!(!session.undo());
        assert!(session.redo() && session.redo());
        assert_eq!(texts(&session)[0], "Paper boats along the gutter");
        assert!(
            !session.record.is_edited(),
            "a line split and joined again is as it was"
        );
        assert!(session.redo());
        assert!(session.record.is_edited());
        assert!(!session.redo());
        assert_eq!(texts(&session).len(), 3);
    }

    #[test]
    fn enter_at_the_start_puts_an_empty_line_above() {
        let mut session = Session::new(timed());
        assert!(session.set_text(1, "\nRacing to the drain", 1));
        let lines = session.record.shown_lines();
        assert_eq!(lines[1].text, "");
        assert_eq!(lines[2].text, "Racing to the drain");
        assert_eq!(lines[2].time, "0:20.00", "the line keeps its time");
        assert!(!session.record.line_edited(&lines[2]));
        // Left empty, the new line goes.
        assert!(session.left(1));
        assert!(!session.record.is_edited());
    }

    #[test]
    fn keys_typed_in_one_box_are_one_step() {
        let mut session = Session::new(timed());
        for typed in ["Waving at the rai", "Waving at the ra", "Waving at the r"] {
            assert!(session.set_text(3, typed, typed.len()));
        }
        assert!(session.set_time(3, "0:41"));
        assert!(session.set_text(3, "Waving at the", 13));
        assert!(session.undo());
        assert_eq!(texts(&session)[3], "Waving at the r");
        assert!(session.undo());
        assert_eq!(session.record.shown_lines()[3].time, "0:40.00");
        assert!(session.undo());
        assert_eq!(session.record.lines, None);
    }

    #[test]
    fn an_emptied_line_goes_when_left_and_comes_back_with_undo() {
        let mut session = Session::new(timed());
        assert!(session.set_text(2, "", 0));
        assert!(!session.left(1), "a line with words stays");
        assert!(session.left(2));
        assert_eq!(texts(&session).len(), 3);
        assert!(session.undo());
        assert_eq!(texts(&session)[2], "Every one a little captain");
    }

    #[test]
    fn a_pasted_text_becomes_lines() {
        // Add lyrics: one empty line, a whole text pasted into it.
        let record = Record::new(
            "spotify:track:y",
            0,
            Original {
                source: Source::Nowhere,
                fetched_at: 0,
                lyrics: None,
            },
        );
        let mut session = Session::new(record);
        assert_eq!(session.record.shown_lines(), vec![EditLine::default()]);
        assert!(!session.record.is_edited(), "nothing added yet");
        let pasted = "Kettle on the window ledge\r\n\r\nSteam across the glass\n\tCounting cars ";
        assert!(session.set_text(0, pasted, pasted.chars().count()));
        assert_eq!(
            texts(&session),
            [
                "Kettle on the window ledge",
                "Steam across the glass",
                "Counting cars"
            ]
        );
        assert_eq!(session.place.unwrap().line, 2);
        let lyrics = session.record.lyrics().unwrap();
        assert!(!lyrics.synced);
        assert!(session.record.is_edited());
        // Pasted in the middle of a line, its tail ends the last line.
        let mut session = Session::new(timed());
        assert!(session.set_text(1, "Racing one\ntwo\nthree to the drain", 20));
        assert_eq!(
            &texts(&session)[1..4],
            ["Racing one", "two", "three to the drain"]
        );
        assert_eq!(
            session.place,
            Some(Caret {
                line: 3,
                field: Field::Text,
                char: 5
            })
        );
    }

    #[test]
    fn reset_puts_the_original_back_and_undo_takes_it_back() {
        let mut session = Session::new(timed());
        assert!(session.set_text(0, "Paper planes along the gutter", 12));
        assert!(session.reset());
        assert_eq!(session.record.lines, None);
        assert_eq!(session.record.lyrics(), session.record.original.lyrics);
        assert!(session.undo());
        assert_eq!(texts(&session)[0], "Paper planes along the gutter");
        assert!(!session.reset() || session.record.lines.is_none());
    }

    #[test]
    fn unchanged_lines_keep_their_word_times() {
        let mut record = timed();
        let words = vec![
            crate::lyrics::WordAt {
                at_ms: 10_000,
                char: 0,
            },
            crate::lyrics::WordAt {
                at_ms: 10_400,
                char: 6,
            },
        ];
        record.original.lyrics.as_mut().unwrap().lines[0].words = words.clone();
        let mut session = Session::new(record);
        assert!(session.set_text(1, "Racing to the drains", 20));
        let lyrics = session.record.lyrics().unwrap();
        assert_eq!(lyrics.lines[0].words, words);
        assert!(session.set_text(0, "Paper boat along the gutter", 10));
        assert!(session.record.lyrics().unwrap().lines[0].words.is_empty());
    }

    #[test]
    fn an_edit_is_kept_and_read_back_and_a_broken_file_is_put_aside() {
        let dir = std::env::temp_dir().join(format!("lyrics-edits-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let mut store = Store::new(dir.clone());
        let mut session = Session::new(timed());
        assert!(session.set_text(3, "Waving at the train", 19));
        let (path, bytes) = store.save(&session.record).expect("kept");
        fastframe_file::write(&path, &bytes).unwrap();
        // Plain JSON: the original, where it came from, and the edit.
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.contains("\"source\": \"lrclib\"") && text.contains("Waving at the train"));
        let mut fresh = Store::new(dir.clone());
        assert_eq!(
            fresh.load(&session.record.uri).as_ref(),
            Some(&session.record)
        );
        assert_eq!(fresh.load("spotify:track:another"), None);
        // A broken file is ignored and kept aside, never read again.
        std::fs::write(&path, b"{ not an edit").unwrap();
        assert_eq!(fresh.load(&session.record.uri), None);
        assert!(!path.exists());
        let mut aside = path.as_os_str().to_owned();
        aside.push(".broken");
        assert!(std::path::Path::new(&aside).exists());
        assert!(
            fresh.writable(&session.record.uri),
            "a broken file is no reason not to edit"
        );
        // An oversized one is not read.
        std::fs::write(&path, vec![b' '; MAX_FILE as usize + 10]).unwrap();
        assert_eq!(fresh.load(&session.record.uri), None);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A file that is there but can't be read, for a moment or for good, or
    /// is of a later form, is left as it is, and its song can't be edited
    /// in this run, so nothing is written over it. Nothing larger than a
    /// file can be is written.
    #[test]
    fn a_file_that_cant_be_read_keeps_its_song_read_only() {
        let dir = std::env::temp_dir().join(format!("lyrics-edits-ro-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let mut session = Session::new(timed());
        assert!(session.set_text(3, "Waving at the train", 19));
        let uri = session.record.uri.clone();

        // A later form.
        let mut store = Store::new(dir.clone());
        let path = store.path(&uri);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(&path, br#"{"format": 99, "uri": "x"}"#).unwrap();
        assert_eq!(store.load(&uri), None);
        assert!(!store.writable(&uri));
        assert_eq!(store.save(&session.record), None);
        assert_eq!(store.load(&uri), None, "nothing was kept in its place");
        assert_eq!(
            std::fs::read(&path).unwrap(),
            br#"{"format": 99, "uri": "x"}"#
        );
        assert!(store.writable("spotify:track:another"));

        // One that can't be opened or read (here a folder in its place) is
        // not put aside.
        std::fs::remove_file(&path).unwrap();
        std::fs::create_dir_all(&path).unwrap();
        let mut store = Store::new(dir.clone());
        assert!(matches!(read(&path), Read::Unreadable));
        assert_eq!(store.load(&uri), None);
        assert!(!store.writable(&uri));
        assert_eq!(store.save(&session.record), None);
        assert!(path.is_dir());
        let mut aside = path.as_os_str().to_owned();
        aside.push(".broken");
        assert!(!std::path::Path::new(&aside).exists());

        // A missing file is no edit, and the song can be edited.
        std::fs::remove_dir(&path).unwrap();
        let mut store = Store::new(dir.clone());
        assert!(matches!(read(&path), Read::Missing));
        assert_eq!(store.load(&uri), None);
        assert!(store.writable(&uri));
        assert!(store.save(&session.record).is_some());

        // Larger than a file can be: not kept.
        let mut store = Store::new(dir.clone());
        let mut huge = Session::new(timed());
        assert!(huge.set_text(0, &"la ".repeat(1_500_000), 0));
        assert_eq!(store.save(&huge.record), None);
        assert_eq!(store.load(&uri), None);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Lines that change nothing (a letter typed and taken away, a split
    /// joined again) are not an edit: kept as none, and when the lyrics
    /// are fetched again they are the new ones', not the old ones'.
    #[test]
    fn an_edit_that_changes_nothing_never_outlives_its_original() {
        let mut session = Session::new(timed());
        assert!(session.set_text(1, "Racing to the drainx", 20));
        assert!(session.set_text(1, "Racing to the drain", 19));
        assert!(session.record.lines.is_some());
        assert!(!session.wins());
        let mut store = Store::new(PathBuf::from("edits-never-written"));
        let (_, bytes) = store.save(&session.record).expect("kept");
        let kept: Record = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(kept.lines, None, "kept as the original");
        assert_eq!(store.load(&session.record.uri).unwrap().lines, None);

        let fresh = Original {
            source: Source::Spotify,
            fetched_at: 1_767_000_100,
            lyrics: Some(Lyrics {
                lines: vec![line(12_000, "Paper boats along the river")],
                synced: true,
                instrumental: false,
            }),
        };
        session.replace_original(fresh.clone());
        assert!(!session.wins());
        assert_eq!(session.record.lines, None);
        assert_eq!(session.record.lyrics(), fresh.lyrics);
        assert!(!session.can_undo(), "steps over the old lyrics are let go");

        // A real edit is never replaced.
        assert!(session.set_text(0, "Paper boats along the canal", 27));
        let edited = session.record.clone();
        session.replace_original(Original {
            lyrics: None,
            ..fresh
        });
        assert_eq!(session.record, edited);
    }

    #[test]
    fn local_files_are_kept_by_their_local_key() {
        let store = Store::new(PathBuf::from("edits"));
        assert_eq!(
            key("spotify:track:0000000000000000000001"),
            "spotify:track:0000000000000000000001"
        );
        assert_eq!(
            store.path("spotify:local:Some+Band:Some+Album:Some+Song:200"),
            store.path(&key("spotify:local:Some+Band:Some+Album:Some+Song:200"))
        );
    }

    // ---- round 185: timing -------------------------------------------------

    fn time_of(session: &Session, index: usize) -> String {
        session.record.shown_lines()[index].time.clone()
    }

    #[test]
    fn a_moved_time_stops_short_of_its_neighbours_the_start_and_the_end() {
        let mut session = Session::new(timed());
        let range = session.time_range(1).unwrap();
        assert_eq!((range.from, range.to), (10_100, 29_900));
        assert_eq!((range.above, range.below), (Some(10_000), Some(30_000)));
        assert_eq!(session.move_time(1, 2_000, None), Some(10_100));
        assert_eq!(time_of(&session, 1), "0:10.10");
        assert_eq!(session.move_time(1, 95_000, None), Some(29_900));
        assert_eq!(session.move_time(0, 0, None), Some(0), "the start");
        assert_eq!(session.move_time(0, 1, None), None, "to the hundredth");
        assert_eq!(session.move_time(3, 900_000, None), Some(200_000), "the end");
        assert_eq!(time_of(&session, 3), "3:20.00");
        // A line whose time is bad has no marker to move, and lines
        // around a bad one go by the good ones.
        assert!(session.set_time(2, "soon"));
        assert_eq!(session.good_time(2), None);
        assert_eq!(session.time_range(1).unwrap().to, 199_900);
    }

    #[test]
    fn one_drag_is_one_step_and_each_nudge_is_one() {
        let mut session = Session::new(timed());
        let drag = session.begin_drag();
        for ms in [21_000, 22_340, 23_456, 24_000] {
            assert!(session.move_time(1, ms, Some(drag)).is_some());
        }
        assert_eq!(time_of(&session, 1), "0:24.00");
        let second = session.begin_drag();
        assert!(session.move_time(1, 25_000, Some(second)).is_some());
        assert!(session.undo());
        assert_eq!(time_of(&session, 1), "0:24.00", "the second drag");
        assert!(session.undo());
        assert_eq!(time_of(&session, 1), "0:20.00", "the whole first drag");
        assert!(!session.can_undo());

        assert!(session.nudge(1, NUDGE_MS));
        assert!(session.nudge(1, NUDGE_MS));
        assert!(session.nudge(1, -FINE_NUDGE_MS));
        assert_eq!(time_of(&session, 1), "0:20.19");
        assert!(session.undo());
        assert_eq!(time_of(&session, 1), "0:20.20");
        assert!(session.undo());
        assert_eq!(time_of(&session, 1), "0:20.10");
        // Nudges stop short of the neighbours too.
        for _ in 0..200 {
            session.nudge(1, -NUDGE_MS);
        }
        assert_eq!(time_of(&session, 1), "0:10.10");
        assert!(!session.nudge(1, -NUDGE_MS), "nothing left to move");
    }

    #[test]
    fn set_to_now_times_a_line_with_or_without_a_time() {
        let mut session = Session::new(timed());
        assert!(session.set_to_now(2, 33_333));
        assert_eq!(time_of(&session, 2), "0:33.33");
        assert!(session.set_time(2, ""));
        assert!(session.set_to_now(2, 45_000), "clamped below the next line");
        assert_eq!(time_of(&session, 2), "0:39.90");
    }

    #[test]
    fn shift_all_moves_every_time_from_a_line_on_together() {
        let mut session = Session::new(timed());
        assert!(session.set_time(2, ""));
        assert!(session.shift_all(1, 500));
        let times: Vec<String> = (0..4).map(|line| time_of(&session, line)).collect();
        assert_eq!(times, ["0:10.00", "0:20.50", "", "0:40.50"]);
        assert!(session.undo());
        assert_eq!(time_of(&session, 3), "0:40.00", "one step");
        // Never before the song's start.
        assert!(session.shift_all(1, -60_000));
        let times: Vec<String> = (0..4).map(|line| time_of(&session, line)).collect();
        assert_eq!(times, ["0:10.00", "0:00.00", "", "0:20.00"]);
        assert!(!session.shift_all(1, -1_000), "already at the start");
        for (typed, ms) in [("+0.5", 500), ("-1.2", -1_200), ("0.25", 250), ("-0:01.5", -1_500)] {
            assert_eq!(parse_shift(typed), Some(ms), "{typed}");
        }
        for typed in ["", "+", "abc", "--1", "+-1"] {
            assert_eq!(parse_shift(typed), None, "{typed}");
        }
    }

    #[test]
    fn a_tap_run_times_line_after_line_and_is_one_step() {
        let mut session = Session::new(timed());
        session.chosen = Some(1);
        session.start_tapping();
        assert_eq!(session.tapping.as_ref().unwrap().next, 1, "from the chosen line");
        assert!(!session.tap(21_000, false), "not before the song plays");
        assert_eq!(time_of(&session, 1), "0:20.00");
        assert!(session.tap(21_004, true));
        assert!(session.tap(31_237, true));
        assert_eq!(time_of(&session, 1), "0:21.00");
        assert_eq!(time_of(&session, 2), "0:31.24");
        assert_eq!(session.tapping.as_ref().unwrap().next, 3);
        // Back: line 2 is next again, its tap taken back.
        assert!(session.tap_back());
        assert_eq!(time_of(&session, 2), "0:30.00");
        assert_eq!(session.tapping.as_ref().unwrap().next, 2);
        assert!(session.tap(32_000, true));
        assert!(session.tap(42_000, true));
        assert!(!session.tap(52_000, true), "every line is timed");
        session.stop_tapping();
        assert!(session.tapping.is_none());
        assert!(session.record.line_edited(&session.record.shown_lines()[3]));
        assert!(session.undo());
        let times: Vec<String> = (0..4).map(|line| time_of(&session, line)).collect();
        assert_eq!(times, ["0:10.00", "0:20.00", "0:30.00", "0:40.00"], "one step");
        assert!(!session.can_undo());

        // A run stepped all the way back leaves nothing to undo.
        session.start_tapping();
        session.tap_next(2);
        assert!(session.tap(33_000, true));
        assert!(session.tap_back());
        assert_eq!(time_of(&session, 2), "0:30.00");
        assert!(!session.can_undo());
        assert!(!session.record.is_edited());
    }

    /// Review of round 185: Reset during a tap run ends the run, so a step
    /// back never reaches into the lyrics put back: not a line they don't
    /// have, nor a time they never had.
    #[test]
    fn reset_ends_a_tap_run_and_a_step_back_leaves_the_original_alone() {
        let mut session = Session::new(timed());
        for words in ["Puddles keeping every cloud", "Nobody waves goodbye"] {
            assert!(session.add_line());
            let last = session.record.shown_lines().len() - 1;
            assert!(session.set_text(last, words, 0));
        }
        session.chosen = Some(5);
        session.start_tapping();
        assert!(session.tap(50_000, true));
        session.confirm_reset = true;
        assert!(session.reset());
        assert!(session.tapping.is_none(), "Reset ends the run");
        assert!(session.shift_from.is_none());
        assert_eq!(session.chosen, None, "line 5 is gone with the edit");
        assert!(!session.tap_back(), "nothing to step back to");
        assert_eq!(session.record.lines, None);

        // Fewer lines: the time a line had before its tap is not written
        // into the original.
        let mut session = Session::new(timed());
        assert!(session.set_time(1, "0:22.00"));
        session.chosen = Some(1);
        session.start_tapping();
        assert!(session.tap(21_000, true));
        assert!(session.reset());
        assert!(!session.tap_back());
        assert_eq!(session.record.lines, None);
        assert!(!session.record.is_edited());
        assert_eq!(time_of(&session, 1), "0:20.00");
        // Undo brings the edit back, as before Reset.
        assert!(session.undo());
        assert_eq!(time_of(&session, 1), "0:21.00");
    }

    /// Review of round 185: an emptied line that goes when the caret
    /// leaves it takes the chosen line along only when it was the chosen
    /// one; a chosen line below it, and the line to tap, move up with their
    /// words.
    #[test]
    fn the_chosen_line_and_the_line_to_tap_follow_a_line_that_goes() {
        let mut session = Session::new(timed());
        session.chosen = Some(3);
        assert!(session.set_text(1, "", 0));
        assert!(session.left(1));
        assert_eq!(session.chosen, Some(2), "the same words, a line up");
        assert_eq!(texts(&session)[2], "Waving at the rain");
        session.chosen = Some(1);
        assert!(session.set_text(1, "", 0));
        assert!(session.left(1));
        assert_eq!(session.chosen, None, "the chosen line went: none is chosen");
        session.chosen = Some(0);
        assert!(session.set_text(1, "", 0));
        assert!(session.left(1));
        assert_eq!(session.chosen, Some(0), "a line above stays");

        let mut session = Session::new(timed());
        assert!(session.set_text(1, "", 0));
        session.chosen = Some(3);
        session.start_tapping();
        assert!(session.left(1));
        assert_eq!(session.tapping.as_ref().unwrap().next, 2);
        assert_eq!(texts(&session)[2], "Waving at the rain");
        // Tap timing begun from the emptied line: the line after it is next.
        let mut session = Session::new(timed());
        assert!(session.set_text(2, "", 0));
        session.chosen = Some(2);
        session.start_tapping();
        assert!(session.left(2));
        assert_eq!(session.tapping.as_ref().unwrap().next, 2);
        assert_eq!(texts(&session)[2], "Waving at the rain");
    }

    #[test]
    fn untimed_lines_in_an_edit_are_shown_but_never_lit_or_given_the_end() {
        let mut session = Session::new(timed());
        assert!(session.set_time(1, ""));
        assert!(session.set_time(3, ""));
        let lyrics = session.record.lyrics().unwrap();
        assert!(lyrics.synced);
        let times: Vec<Option<u32>> = lyrics.lines.iter().map(|line| line.at_ms).collect();
        assert_eq!(times, [Some(10_000), None, Some(30_000), None]);
        assert_eq!(lyrics.active_line(25_000), Some(0));
        assert_eq!(lyrics.active_line(199_999), Some(2));
        assert_eq!(lyrics.active_line(200_000), Some(2), "not the last line at the end");
    }

    #[test]
    fn an_import_is_one_step_and_reset_still_gives_the_original() {
        let mut session = Session::new(timed());
        assert!(session.set_text(0, "Paper boats along the river", 27));
        let file = "[00:10.00]Paper boats along the gutter\n[00:21.50]Racing to the drain\n\
                    [00:25.00]A line the file adds\n[00:30.00]Every one a little captain\n";
        assert!(session.import(crate::lrc::parse(file.as_bytes()).unwrap()));
        assert_eq!(
            texts(&session),
            [
                "Paper boats along the gutter",
                "Racing to the drain",
                "A line the file adds",
                "Every one a little captain",
            ]
        );
        let shown = session.record.shown_lines();
        let edited: Vec<bool> = shown
            .iter()
            .map(|line| session.record.line_edited(line))
            .collect();
        // The first line is as found again; the second has a new time; the
        // third is new; the fourth is as found.
        assert_eq!(edited, [false, true, true, false]);
        assert_eq!(shown[1].time, "0:21.50");
        assert!(session.record.is_edited());

        // One step: Undo gives back what was typed before.
        assert!(session.undo());
        assert_eq!(texts(&session)[0], "Paper boats along the river");
        assert_eq!(texts(&session).len(), 4);
        assert!(session.redo());
        assert_eq!(texts(&session)[2], "A line the file adds");

        // The original stays: Reset gives it, Show original shows it.
        assert!(session.reset());
        assert!(!session.record.is_edited());
        assert_eq!(texts(&session)[3], "Waving at the rain");

        // A file just like the original changes nothing.
        let same = "[00:10.00]Paper boats along the gutter\n[00:20.00]Racing to the drain\n\
                    [00:30.00]Every one a little captain\n[00:40.00]Waving at the rain\n";
        let steps = session.undo.len();
        assert!(!session.import(crate::lrc::parse(same.as_bytes()).unwrap()));
        assert_eq!(session.undo.len(), steps);
        assert!(!session.import(Vec::new()));
    }

    /// An import whose edit would be too large to keep is refused before
    /// anything changes: it is never shown and then lost.
    #[test]
    fn an_import_too_large_to_keep_changes_nothing() {
        let mut session = Session::new(timed());
        let before = session.record.shown_lines();
        let huge: Vec<EditLine> = (0..4_000)
            .map(|n| EditLine {
                time: format_time(n * 1_000),
                text: "la ".repeat(400),
                from: None,
            })
            .collect();
        assert!(!session.import(huge.clone()));
        assert_eq!(session.record.shown_lines(), before);
        assert!(!session.can_undo());
        assert!(!session.record.is_edited());
        assert!(!session.fits(&huge));
        // A song's worth fits.
        let small = vec![EditLine {
            time: "0:01.00".into(),
            text: "A line of my own".into(),
            from: None,
        }];
        assert!(session.fits(&small));
        assert!(session.import(small));
    }
}
