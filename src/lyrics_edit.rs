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
    /// any line has a good time ([`check_times`]): a line without one is
    /// passed over, taking the next good line's time (the song's end after
    /// the last), so it never lights up on its own. A line unchanged keeps
    /// the original's word times.
    pub fn lyrics_of(&self, lines: &[EditLine]) -> Option<Lyrics> {
        if lines.iter().all(|line| line.text.trim().is_empty()) {
            return None;
        }
        let checks = check_times(lines, self.duration_ms);
        let last_good = checks.iter().rev().find_map(TimeCheck::good);
        let Some(last_good) = last_good else {
            return Some(Lyrics {
                lines: lines
                    .iter()
                    .map(|line| Line {
                        at_ms: None,
                        text: line.text.clone(),
                        words: Vec::new(),
                    })
                    .collect(),
                synced: false,
                instrumental: false,
            });
        };
        let mut next = self.duration_ms.max(last_good.saturating_add(1));
        let mut timed = vec![Line::default(); lines.len()];
        for (index, line) in lines.iter().enumerate().rev() {
            let good = checks[index].good();
            if let Some(at) = good {
                next = at;
            }
            let words = match (good, line.from.and_then(|from| self.original_line(from))) {
                (Some(_), Some(original)) if !self.line_edited(line) => original.words.clone(),
                _ => Vec::new(),
            };
            timed[index] = Line {
                at_ms: Some(next),
                text: line.text.clone(),
                words,
            };
        }
        Some(Lyrics {
            lines: timed,
            synced: true,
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
        let digest = Sha1::digest(key(uri).as_bytes());
        let name: String = digest.iter().map(|byte| format!("{byte:02x}")).collect();
        self.dir.join(format!("{name}.json"))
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
        let mut record = record.clone();
        if !record.is_edited() {
            record.lines = None;
        }
        let bytes = serde_json::to_vec_pretty(&record).unwrap_or_default();
        if bytes.len() as u64 > MAX_FILE {
            log::warn!(
                "an edit of lyrics wasn't kept: {} bytes is more than {MAX_FILE}",
                bytes.len()
            );
            return None;
        }
        let path = self.path(&record.uri);
        self.saved.insert(key(&record.uri), record);
        Some((path, bytes))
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
    /// The box being typed in, whose keys are one step together.
    typing: Option<(usize, Field)>,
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
}

impl Session {
    pub fn new(record: Record) -> Self {
        Self {
            record,
            undo: Vec::new(),
            redo: Vec::new(),
            typing: None,
            editing: false,
            show_original: false,
            confirm_reset: false,
            caret: None,
            place: None,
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
            self.typing = None;
            self.place = None;
            self.caret = None;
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
    /// together.
    fn step(&mut self, typing: Option<(usize, Field)>) {
        if typing.is_none() || typing != self.typing {
            self.undo.push(self.snapshot());
            if self.undo.len() > MAX_STEPS {
                self.undo.remove(0);
            }
        }
        self.typing = typing;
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
        self.step(Some((index, Field::Time)));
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
            self.step(Some((index, Field::Text)));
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
        self.typing = None;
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
        self.typing = None;
        let count = self.record.shown_lines().len();
        self.place = snapshot.caret.filter(|caret| caret.line < count);
        // Lines may have come or gone: the caret is where it is put back.
        self.caret = self.place;
    }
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
        // It takes the next line's time, so it is passed over.
        assert_eq!(lyrics.lines[2].at_ms, Some(40_000));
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
}
