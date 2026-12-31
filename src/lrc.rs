//! Lyrics as an `.lrc` file (round 186): written from the lyrics on show,
//! and read back into the lyrics editor.
//!
//! What is written is standard LRC: a few tags from the song's own details
//! (`[ti:]`, `[ar:]`, `[al:]`, `[length:]`), then a line each, `[mm:ss.xx]`
//! and its words for a line with a time, the words alone for one without;
//! UTF-8 without a byte-order mark, a line feed after each line.
//!
//! A time is written to the hundredth, `[mm:ss.xx]`, or to the thousandth,
//! `[mm:ss.xxx]`, when it has one (as the editor keeps it), so a file read
//! back gives the same times.
//!
//! What is read is taken generously: `[mm:ss]`, `[m:ss]`, a tenth, a
//! hundredth or a thousandth of a second, several times before one line's
//! words (a line for each, in order of time), `[offset:±ms]`, the file's own
//! tags left out, the word times of enhanced LRC (`<mm:ss.xx>`) taken out of
//! the words, a byte-order mark, CRLF; a file with no times at all is lyrics
//! without timing. A time that can't be right is kept as it was written, to
//! be marked by the editor ([`crate::lyrics_edit::check_times`]), never
//! changed.
//!
//! Three numbers without a fraction, `[a:b:c]`, are minutes, seconds and
//! hundredths (`[mm:ss:xx]`, as older tools write); hours are read only
//! with a fraction, `[h:mm:ss.xx]`.
//!
//! Only the tags LRC defines are the file's own ([`TAG_KEYS`]); any other
//! bracket at a line's start that isn't a time, such as `[Chorus]`, is part
//! of the words.
//!
//! Text that isn't UTF-8 (nor UTF-16 with its mark) is read as Windows-1252,
//! the encoding older Windows tools wrote, and the import says so.

use crate::lyrics::Lyrics;
use crate::lyrics_edit::{EditLine, format_time, parse_time};

/// The largest file read: far more than the words of any song.
pub const MAX_FILE: usize = 1 << 20;
/// The most times one line may have: a chorus sung far more often than any
/// song sings one.
pub const MAX_TIMES_PER_LINE: usize = 64;
/// The longest line read, in characters, times and word times included.
pub const MAX_LINE_CHARS: usize = 4_096;
/// The most lines a file may become, each time of a line counted.
pub const MAX_LINES: usize = 5_000;
/// The most words, in bytes, a file may become: a line's words are copied
/// for each of its times, and the copies can't add up to more than a file
/// could hold.
pub const MAX_TEXT: usize = MAX_FILE;
/// The largest `[offset:]` taken, a day either way; a larger one is left
/// out, as no song is that long.
const MAX_OFFSET_MS: i64 = 86_400_000;
/// The tags LRC defines: on a line alone, the file's own, not words.
pub const TAG_KEYS: [&str; 13] = [
    "ti", "ar", "al", "au", "by", "offset", "length", "re", "ve", "tool", "la", "id", "#",
];

/// The song's own details, for the tags at the top of a written file.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Tags {
    pub title: String,
    pub artist: String,
    pub album: String,
    /// The song's length; 0 when not known.
    pub length_ms: u32,
}

/// `lyrics` as an `.lrc` file's text, `tags` at its top.
pub fn export(lyrics: &Lyrics, tags: &Tags) -> String {
    let mut out = String::new();
    for (key, value) in [
        ("ti", &tags.title),
        ("ar", &tags.artist),
        ("al", &tags.album),
    ] {
        let value = tag_value(value);
        if !value.is_empty() {
            out.push_str(&format!("[{key}:{value}]\n"));
        }
    }
    if tags.length_ms > 0 {
        let seconds = tags.length_ms / 1_000;
        out.push_str(&format!("[length:{}:{:02}]\n", seconds / 60, seconds % 60));
    }
    for line in &lyrics.lines {
        let text = line.text.replace(['\r', '\n'], " ");
        match line.at_ms.filter(|_| lyrics.synced) {
            Some(at_ms) => out.push_str(&format!("{}{text}\n", time_tag(at_ms))),
            // An untimed blank line would come back as nothing.
            None if text.trim().is_empty() => {}
            None => {
                out.push_str(&text);
                out.push('\n');
            }
        }
    }
    out
}

/// A tag's value on one line, without the brackets that would end it.
fn tag_value(value: &str) -> String {
    value
        .chars()
        .map(|char| match char {
            '[' => '(',
            ']' => ')',
            char if char.is_control() => ' ',
            char => char,
        })
        .collect::<String>()
        .trim()
        .to_owned()
}

/// `[mm:ss.xx]`, or `[mm:ss.xxx]` for a time with a thousandth, so it is
/// read back as it was.
fn time_tag(ms: u32) -> String {
    let (minutes, seconds, fraction) = (ms / 60_000, ms / 1_000 % 60, ms % 1_000);
    if fraction.is_multiple_of(10) {
        format!("[{minutes:02}:{seconds:02}.{:02}]", fraction / 10)
    } else {
        format!("[{minutes:02}:{seconds:02}.{fraction:03}]")
    }
}

/// A name for the file of `title`'s lyrics that Windows (and every other
/// system) takes: no `<>:"/\|?*` or control characters, no name Windows
/// keeps for itself before the first dot (CON, PRN, AUX, NUL, COM0-9 and
/// LPT0-9, with ¹²³ too, in any case, a space before the dot included), not
/// ending in a dot or a space, 120 characters at most before `.lrc`.
pub fn file_name(title: &str) -> String {
    let cleaned: String = title
        .chars()
        .map(|char| match char {
            '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*' => ' ',
            char if char.is_control() => ' ',
            char => char,
        })
        .collect();
    let mut name = cleaned.split_whitespace().collect::<Vec<_>>().join(" ");
    if name.chars().count() > 120 {
        name = name.chars().take(120).collect();
    }
    let mut name = name.trim_end_matches(['.', ' ']).trim().to_owned();
    if name.is_empty() {
        name = "lyrics".to_owned();
    }
    // Windows reads the name before its first dot, spaces at its end
    // left out, as the device: a `_` after it makes it a name.
    let stem_end = name.find('.').unwrap_or(name.len());
    let stem = name[..stem_end].trim_end_matches(' ');
    if reserved_name(stem) {
        name.insert(stem.len(), '_');
    }
    format!("{name}.lrc")
}

/// A name Windows keeps for a device, in any case.
fn reserved_name(stem: &str) -> bool {
    let upper = stem.to_uppercase();
    if matches!(upper.as_str(), "CON" | "PRN" | "AUX" | "NUL") {
        return true;
    }
    let Some(number) = upper
        .strip_prefix("COM")
        .or_else(|| upper.strip_prefix("LPT"))
    else {
        return false;
    };
    let mut chars = number.chars();
    matches!(
        (chars.next(), chars.next()),
        (Some('0'..='9' | '¹' | '²' | '³'), None)
    )
}

/// Why a file couldn't be read as lyrics.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ImportError {
    /// Larger than [`MAX_FILE`], or past one of the limits on what it
    /// becomes ([`MAX_TIMES_PER_LINE`], [`MAX_LINE_CHARS`], [`MAX_LINES`],
    /// [`MAX_TEXT`]).
    TooLarge,
    /// Not text: a NUL, or control characters where Windows-1252 would be
    /// read.
    NotText,
    /// Text, but no line with words or a time.
    Empty,
}

/// A line read, before the lines are put in order.
struct Read {
    /// The time, when it is one; the order it is put in.
    at_ms: Option<i64>,
    /// The time box: a good time as the editor writes it, a bad one as it
    /// was written, nothing for no time.
    time: String,
    text: String,
}

/// The lines of an `.lrc` file's `bytes`, as the editor's lines: each with
/// its time as the editor writes one, or as written when it can't be right.
pub fn parse(bytes: &[u8]) -> Result<Vec<EditLine>, ImportError> {
    parse_file(bytes).map(|file| file.lines)
}

/// An `.lrc` file read ([`parse_file`]).
#[derive(Debug, PartialEq, Eq)]
pub struct File {
    pub lines: Vec<EditLine>,
    /// It wasn't UTF-8 (nor UTF-16 with its mark), so it was read as
    /// Windows-1252.
    pub windows_1252: bool,
}

/// [`parse`], and how the file's text was read.
pub fn parse_file(bytes: &[u8]) -> Result<File, ImportError> {
    if bytes.len() > MAX_FILE {
        return Err(ImportError::TooLarge);
    }
    let (text, windows_1252) = decode(bytes).ok_or(ImportError::NotText)?;
    let mut offset_ms: i64 = 0;
    let mut read: Vec<Read> = Vec::new();
    let mut words_read = 0usize;
    for raw in text.lines() {
        let raw = raw.trim_end_matches('\r');
        // Counted only as far as the limit, so a long line costs no more.
        if raw.chars().nth(MAX_LINE_CHARS).is_some() {
            return Err(ImportError::TooLarge);
        }
        let trimmed = raw.trim();
        // One of the file's own tags, on a line alone: up to the line's
        // last bracket, which may have brackets in its value.
        if let Some((key, value)) = trimmed
            .strip_prefix('[')
            .and_then(|inner| inner.strip_suffix(']'))
            .and_then(|inner| inner.split_once(':'))
            && is_tag_key(key)
        {
            if key.trim().eq_ignore_ascii_case("offset")
                && let Some(ms) = parse_offset(value)
            {
                offset_ms = ms;
            }
            continue;
        }
        let mut rest = raw.trim_start();
        let mut times: Vec<(Option<i64>, String)> = Vec::new();
        while let Some(inner) = rest.strip_prefix('[') {
            let Some(end) = inner.find(']') else {
                break;
            };
            let Some(time) = time_tag_value(&inner[..end]) else {
                break;
            };
            if times.len() == MAX_TIMES_PER_LINE {
                return Err(ImportError::TooLarge);
            }
            times.push(time);
            rest = &inner[end + 1..];
        }
        let words = strip_word_times(rest);
        let words = words.trim();
        // A blank line without a time is no line.
        let copies = if times.is_empty() {
            usize::from(!words.is_empty())
        } else {
            times.len()
        };
        words_read = words_read.saturating_add(words.len().saturating_mul(copies));
        if read.len() + copies > MAX_LINES || words_read > MAX_TEXT {
            return Err(ImportError::TooLarge);
        }
        if times.is_empty() {
            if !words.is_empty() {
                read.push(Read {
                    at_ms: None,
                    time: String::new(),
                    text: words.to_owned(),
                });
            }
            continue;
        }
        for (at_ms, written) in times {
            read.push(Read {
                at_ms,
                time: written,
                text: words.to_owned(),
            });
        }
    }
    if read.is_empty() {
        return Err(ImportError::Empty);
    }
    // The offset moves every time; one that comes out before the song's
    // start is no time, kept as it came out to be marked.
    for line in &mut read {
        if let Some(at_ms) = line.at_ms.as_mut() {
            // Both are far from the ends of an i64: a time is at most a
            // u32 of milliseconds, an offset at most a day.
            *at_ms = at_ms.saturating_sub(offset_ms);
            line.time = if *at_ms >= 0 {
                format_time(u32::try_from(*at_ms).unwrap_or(u32::MAX))
            } else {
                format!(
                    "-{}",
                    format_time(u32::try_from(at_ms.unsigned_abs()).unwrap_or(u32::MAX))
                )
            };
        }
    }
    // In order of time; a line without a good one stays after the line it
    // followed, so a file already in order keeps its order.
    let mut key = i64::MIN;
    let mut keyed: Vec<(i64, Read)> = read
        .into_iter()
        .map(|line| {
            if let Some(at_ms) = line.at_ms.filter(|at_ms| *at_ms >= 0) {
                key = at_ms;
            }
            (key, line)
        })
        .collect();
    keyed.sort_by_key(|(key, _)| *key);
    let lines = keyed
        .into_iter()
        .map(|(_, line)| EditLine {
            time: line.time,
            text: line.text,
            from: None,
        })
        .collect();
    Ok(File {
        lines,
        windows_1252,
    })
}

/// The file's text: UTF-8, a mark before it or not, or UTF-16 with its
/// mark; else Windows-1252 (true), when that gives text without control
/// characters. `None` for anything else, and for text with a NUL in it.
fn decode(bytes: &[u8]) -> Option<(String, bool)> {
    let utf16 = |bytes: &[u8], little: bool| -> Option<String> {
        if !bytes.len().is_multiple_of(2) {
            return None;
        }
        let units: Vec<u16> = bytes
            .as_chunks::<2>()
            .0
            .iter()
            .map(|&pair| {
                if little {
                    u16::from_le_bytes(pair)
                } else {
                    u16::from_be_bytes(pair)
                }
            })
            .collect();
        String::from_utf16(&units).ok()
    };
    let (text, windows_1252) = if let Some(rest) = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]) {
        (String::from_utf8(rest.to_vec()).ok()?, false)
    } else if let Some(rest) = bytes.strip_prefix(&[0xFF, 0xFE]) {
        (utf16(rest, true)?, false)
    } else if let Some(rest) = bytes.strip_prefix(&[0xFE, 0xFF]) {
        (utf16(rest, false)?, false)
    } else if let Ok(text) = std::str::from_utf8(bytes) {
        (text.to_owned(), false)
    } else {
        // Every byte is a character in Windows-1252: what isn't text shows
        // as control characters (those it leaves undefined among them),
        // which no lyrics have. Tabs, line ends and the old end-of-file
        // mark are text.
        let (text, _) = encoding_rs::WINDOWS_1252.decode_without_bom_handling(bytes);
        let binary = text
            .chars()
            .any(|char| char.is_control() && !matches!(char, '\t' | '\n' | '\r' | '\x0c' | '\x1a'));
        if binary {
            return None;
        }
        (text.into_owned(), true)
    };
    (!text.contains('\0')).then_some((text, windows_1252))
}

/// A tag that is a time: digits, a colon, digits, and perhaps a point (or a
/// colon) and more digits, or with hours before. The time it is, when it
/// can be one (`None` for `[01:75.00]`, a minus, and other impossible
/// ones), and how it was written.
fn time_tag_value(tag: &str) -> Option<(Option<i64>, String)> {
    let tag = tag.trim();
    let body = tag.strip_prefix('-').unwrap_or(tag);
    let shaped = !body.is_empty()
        && body.contains(':')
        && body
            .chars()
            .all(|char| char.is_ascii_digit() || matches!(char, ':' | '.' | ','))
        && body
            .chars()
            .next()
            .is_some_and(|char| char.is_ascii_digit());
    if !shaped {
        return None;
    }
    if tag.starts_with('-') {
        return Some((None, tag.to_owned()));
    }
    // `[mm:ss:xx]`, a colon before the hundredths, as some files write:
    // three numbers without a fraction are never hours, which are read
    // only with one (`[h:mm:ss.xx]`).
    let parts: Vec<&str> = body.split(':').collect();
    let normal = if parts.len() == 3 && !body.contains(['.', ',']) {
        format!("{}:{}.{}", parts[0], parts[1], parts[2])
    } else {
        body.to_owned()
    };
    Some((parse_time(&normal).map(i64::from), tag.to_owned()))
}

/// Whether `key` is one of the tags LRC defines ([`TAG_KEYS`]), in any
/// case.
fn is_tag_key(key: &str) -> bool {
    let key = key.trim();
    TAG_KEYS.iter().any(|known| known.eq_ignore_ascii_case(key))
}

/// `+500`, `-250`, `500`, in milliseconds; `None` past a day either way.
fn parse_offset(value: &str) -> Option<i64> {
    let value = value.trim();
    let digits = value.strip_prefix('+').unwrap_or(value);
    digits
        .parse::<i64>()
        .ok()
        .filter(|ms| ms.unsigned_abs() <= MAX_OFFSET_MS.unsigned_abs())
}

/// The longest word time looked for after a `<`: `<hhh:mm:ss.xxx>` and
/// more fit.
const WORD_TIME_CHARS: usize = 24;

/// The words without enhanced LRC's word times (`<mm:ss.xx>`), with no
/// more than one space where one was. Each `<` looks only a word time's
/// length ahead for its `>`, so a line of them takes no longer than its
/// length.
fn strip_word_times(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    let mut stripped = false;
    while let Some(start) = rest.find('<') {
        let after = &rest[start + 1..];
        // `>` is a byte of its own in UTF-8: where it is found is a
        // character's start.
        let end = after
            .bytes()
            .take(WORD_TIME_CHARS)
            .position(|byte| byte == b'>');
        match end {
            Some(end) if time_tag_value(&after[..end]).is_some() => {
                out.push_str(&rest[..start]);
                rest = &after[end + 1..];
                stripped = true;
            }
            _ => {
                out.push_str(&rest[..=start]);
                rest = after;
            }
        }
    }
    out.push_str(rest);
    if stripped {
        out.split_whitespace().collect::<Vec<_>>().join(" ")
    } else {
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lyrics::Line;

    fn timed(at_ms: u32, text: &str) -> Line {
        Line {
            at_ms: Some(at_ms),
            text: text.to_owned(),
            words: Vec::new(),
        }
    }

    fn untimed(text: &str) -> Line {
        Line {
            at_ms: None,
            text: text.to_owned(),
            words: Vec::new(),
        }
    }

    fn lines(text: &str) -> Vec<(String, String)> {
        parse(text.as_bytes())
            .expect("lyrics")
            .into_iter()
            .map(|line| (line.time, line.text))
            .collect()
    }

    fn pair(time: &str, text: &str) -> (String, String) {
        (time.to_owned(), text.to_owned())
    }

    #[test]
    fn written_lyrics_read_back_the_same() {
        let lyrics = Lyrics {
            lines: vec![
                timed(0, "Chalk on the pavement"),
                timed(4_250, "Rain on the way"),
                timed(5_005, "A thousandth kept"),
                untimed("A line left without a time"),
                timed(61_070, ""),
                timed(3_725_500, "Long past the hour"),
            ],
            synced: true,
            instrumental: false,
        };
        let tags = Tags {
            title: "Paper [Boats]".into(),
            artist: "Nobody Real".into(),
            album: String::new(),
            length_ms: 225_400,
        };
        let text = export(&lyrics, &tags);
        assert_eq!(
            text,
            "[ti:Paper (Boats)]\n[ar:Nobody Real]\n[length:3:45]\n\
             [00:00.00]Chalk on the pavement\n[00:04.25]Rain on the way\n\
             [00:05.005]A thousandth kept\n\
             A line left without a time\n[01:01.07]\n[62:05.50]Long past the hour\n"
        );
        assert!(!text.starts_with('\u{feff}') && !text.contains('\r'));
        let back = parse(text.as_bytes()).unwrap();
        let shown: Vec<(Option<u32>, &str)> = back
            .iter()
            .map(|line| (parse_time(&line.time), line.text.as_str()))
            .collect();
        let wanted: Vec<(Option<u32>, &str)> = lyrics
            .lines
            .iter()
            .map(|line| (line.at_ms, line.text.as_str()))
            .collect();
        assert_eq!(shown, wanted);
        assert_eq!(back[0].time, "0:00.00");

        // Lyrics without timing are written as words alone, and read back
        // without times.
        let plain = Lyrics {
            lines: vec![untimed("One"), untimed(""), untimed("Two")],
            synced: false,
            instrumental: false,
        };
        let text = export(&plain, &Tags::default());
        assert_eq!(text, "One\nTwo\n");
        assert_eq!(lines(&text), vec![pair("", "One"), pair("", "Two")]);
    }

    #[test]
    fn every_form_of_time_is_read() {
        // Three numbers without a fraction are minutes, seconds and
        // hundredths; hours come only with a fraction.
        let text = "[01:02]a\n[1:03]b\n[01:04.5]c\n[01:05.25]d\n[01:06.125]e\n[01:07:50]f\n[1:08:03]h\n[1:01:08.00]g\n";
        assert_eq!(
            lines(text),
            vec![
                pair("1:02.00", "a"),
                pair("1:03.00", "b"),
                pair("1:04.50", "c"),
                pair("1:05.25", "d"),
                pair("1:06.125", "e"),
                pair("1:07.50", "f"),
                pair("1:08.03", "h"),
                pair("1:01:08.00", "g"),
            ]
        );
    }

    #[test]
    fn several_times_on_a_line_are_a_line_each_in_order() {
        let text = "[00:10.00]Verse\n[00:05.00][00:20.00]Again and again\n[00:15.00]Middle\nAfter the middle\n";
        assert_eq!(
            lines(text),
            vec![
                pair("0:05.00", "Again and again"),
                pair("0:10.00", "Verse"),
                pair("0:15.00", "Middle"),
                pair("", "After the middle"),
                pair("0:20.00", "Again and again"),
            ]
        );
    }

    #[test]
    fn an_offset_moves_every_time_either_way() {
        // A positive offset shows the words sooner.
        let later = "[offset:+500]\n[00:01.00]one\n[00:02.00]two\n";
        assert_eq!(
            lines(later),
            vec![pair("0:00.50", "one"), pair("0:01.50", "two")]
        );
        let sooner = "[00:01.00]one\n[offset:-250]\n";
        assert_eq!(lines(sooner), vec![pair("0:01.25", "one")]);
        // Before the song's start: kept to be marked, not made 0:00.
        let before = "[offset:1500]\n[00:01.00]one\n[00:02.00]two\n";
        let read = lines(before);
        assert_eq!(read, vec![pair("-0:00.50", "one"), pair("0:00.50", "two")]);
        assert_eq!(parse_time(&read[0].0), None);
        // An offset past a day either way, or past an i64, is left out.
        for absurd in [
            "99999999999999999",
            "-9223372036854775808",
            "+86400001",
            "99999999999999999999999",
        ] {
            let text = format!("[offset:{absurd}]\n[00:01.00]one\n");
            assert_eq!(lines(&text), vec![pair("0:01.00", "one")], "{absurd}");
        }
        let day = "[offset:-86400000]\n[00:01.00]one\n";
        assert_eq!(lines(day), vec![pair("24:00:01.00", "one")]);
    }

    #[test]
    fn word_times_go_and_the_file_s_own_tags_are_left_out() {
        let text = "\u{feff}[ti:Somewhere]\r\n[ar:Someone]\r\n[by:anyone]\r\n[length: 03:20]\r\n[re:a tool]\r\n\
                    [00:12.00]<00:12.00>Stars <00:12.40>in <00:12.80>a <00:13.10>jar\r\n\
                    [00:14.00] <00:14.00> Keep <00:14.50> the <00:15.00> light \r\n\
                    [Chorus]\r\n";
        assert_eq!(
            lines(text),
            vec![
                pair("0:12.00", "Stars in a jar"),
                pair("0:14.00", "Keep the light"),
                pair("", "[Chorus]"),
            ]
        );
        // Only the tags LRC defines are the file's own: any other bracket
        // at a line's start is words, written back as they were.
        let text = "[TI:Paper [Boats]]\n[la:xx]\n[#:a note]\n[Bridge: both]\n[00:20.00][Chorus: all]\n[Outro:]\n";
        let read = lines(text);
        assert_eq!(
            read,
            vec![
                pair("", "[Bridge: both]"),
                pair("0:20.00", "[Chorus: all]"),
                pair("", "[Outro:]"),
            ]
        );
        let back = export(
            &Lyrics {
                lines: vec![untimed("[Bridge: both]"), timed(20_000, "[Chorus: all]")],
                synced: true,
                instrumental: false,
            },
            &Tags::default(),
        );
        assert_eq!(
            lines(&back),
            vec![pair("", "[Bridge: both]"), pair("0:20.00", "[Chorus: all]")]
        );
        // A word time is looked for only a short way after its `<`: a line
        // of them is read in one pass, and what isn't one stays.
        let angles = "[00:01.00]".to_owned() + &"<".repeat(3_000) + "<00:01.50>end";
        assert_eq!(
            lines(&angles),
            vec![pair("0:01.00", &("<".repeat(3_000) + "end"))]
        );
        assert_eq!(
            lines("[00:01.00]a <b> c <00:01.20>d\n"),
            vec![pair("0:01.00", "a <b> c d")]
        );
    }

    #[test]
    fn a_file_without_times_is_lyrics_without_timing() {
        let text = "First of all\n\n  Second of all  \nThird <not a time>\n";
        assert_eq!(
            lines(text),
            vec![
                pair("", "First of all"),
                pair("", "Second of all"),
                pair("", "Third <not a time>"),
            ]
        );
    }

    #[test]
    fn impossible_times_are_kept_as_written_to_be_marked() {
        let text = "[00:01.00]fine\n[01:75.00]seconds past sixty\n[00:03.00]fine again\n";
        let read = lines(text);
        assert_eq!(
            read,
            vec![
                pair("0:01.00", "fine"),
                pair("01:75.00", "seconds past sixty"),
                pair("0:03.00", "fine again"),
            ]
        );
        let checks = crate::lyrics_edit::check_times(&parse(text.as_bytes()).unwrap(), 0);
        assert_eq!(
            checks[1],
            crate::lyrics_edit::TimeCheck::Bad(crate::lyrics_edit::Problem::NotATime)
        );
        // Past the song's end: read as it is; the editor marks it.
        let late = parse(b"[59:00.00]late\n").unwrap();
        assert_eq!(late[0].time, "59:00.00");
        assert_eq!(
            crate::lyrics_edit::check_times(&late, 200_000)[0],
            crate::lyrics_edit::TimeCheck::Bad(crate::lyrics_edit::Problem::PastTheEnd)
        );
    }

    #[test]
    fn a_bad_file_is_refused() {
        assert_eq!(parse(b""), Err(ImportError::Empty));
        assert_eq!(parse(b"\n \r\n"), Err(ImportError::Empty));
        assert_eq!(
            parse(b"[ti:Only tags]\n[ar:Here]\n"),
            Err(ImportError::Empty)
        );
        assert_eq!(parse(b"\x89PNG\r\n\x1a\n\0\0\0"), Err(ImportError::NotText));
        // Not UTF-8, and control characters as Windows-1252: not text.
        assert_eq!(parse(&[0xC3, 0x01, b'a']), Err(ImportError::NotText));
        assert_eq!(parse(&[b'a', 0x81, b'b']), Err(ImportError::NotText));
        assert_eq!(parse(b"text\0more"), Err(ImportError::NotText));
        assert_eq!(parse(&vec![b'a'; MAX_FILE + 1]), Err(ImportError::TooLarge));
        // UTF-16 with its mark is text.
        let mut utf16 = vec![0xFF, 0xFE];
        for unit in "[00:01.00]Hi".encode_utf16() {
            utf16.extend(unit.to_le_bytes());
        }
        assert_eq!(parse(&utf16).unwrap()[0].text, "Hi");
        // Text that isn't UTF-8 is read as Windows-1252, and says so.
        let western = parse_file(b"[00:01.00]Caf\xe9 au lait \x96 \x93two\x94\r\n").unwrap();
        assert!(western.windows_1252);
        assert_eq!(
            western.lines[0].text,
            "Caf\u{e9} au lait \u{2013} \u{201c}two\u{201d}"
        );
        assert!(
            !parse_file("[00:01.00]Caf\u{e9}".as_bytes())
                .unwrap()
                .windows_1252
        );
    }

    /// A file can't make far more lines, or far longer ones, than a song
    /// has: past the limits it is refused as too large, before its lines
    /// are copied out.
    #[test]
    fn a_file_past_the_limits_is_too_large() {
        let tags = |count: usize| "[00:01.00]".repeat(count) + "words\n";
        // More times on a line than the limit.
        assert_eq!(
            parse(tags(MAX_TIMES_PER_LINE + 1).as_bytes()),
            Err(ImportError::TooLarge)
        );
        // Many times, each copying a long line's words.
        let copies = "[0:01]".repeat(1_000) + &"w".repeat(1_000) + "\n";
        assert_eq!(parse(copies.as_bytes()), Err(ImportError::TooLarge));
        // A line longer than any line of lyrics.
        let long = "[00:01.00]".to_owned() + &"w".repeat(MAX_LINE_CHARS + 1) + "\n";
        assert_eq!(parse(long.as_bytes()), Err(ImportError::TooLarge));
        // More lines than the limit.
        let many = "la\n".repeat(MAX_LINES + 1);
        assert_eq!(parse(many.as_bytes()), Err(ImportError::TooLarge));
        // Up to the limits is fine.
        assert_eq!(
            parse(tags(MAX_TIMES_PER_LINE).as_bytes()).unwrap().len(),
            MAX_TIMES_PER_LINE
        );
        assert_eq!(
            parse("la\n".repeat(MAX_LINES).as_bytes()).unwrap().len(),
            MAX_LINES
        );
        // Words copied by times count towards a limit on all the words: a
        // file under a mebibyte can't become a gigabyte of lines.
        let wide = ("[0:01]".repeat(MAX_TIMES_PER_LINE) + &"w".repeat(MAX_LINE_CHARS - 400) + "\n")
            .repeat(20);
        assert!(wide.len() < MAX_FILE);
        assert_eq!(parse(wide.as_bytes()), Err(ImportError::TooLarge));
        // The shape of a file made to use up memory: a megabyte-long line
        // of times, then words.
        let crafted = "[0:01]".repeat(80_000) + &"w".repeat(500_000);
        assert_eq!(parse(crafted.as_bytes()), Err(ImportError::TooLarge));
    }

    #[test]
    fn file_names_are_safe_on_windows() {
        assert_eq!(file_name("Paper Boats"), "Paper Boats.lrc");
        assert_eq!(file_name("What? / Why: \"now\""), "What Why now.lrc");
        assert_eq!(file_name("Ends with dots..."), "Ends with dots.lrc");
        assert_eq!(file_name("  "), "lyrics.lrc");
        assert_eq!(file_name("con"), "con_.lrc");
        assert_eq!(file_name("COM1"), "COM1_.lrc");
        assert_eq!(file_name("Comet"), "Comet.lrc");
        assert_eq!(file_name(&"x".repeat(300)).chars().count(), 124);
        // Windows reads the name before the first dot, spaces at its end
        // left out, as the device, in any case.
        assert_eq!(file_name("nul.live"), "nul_.live.lrc");
        assert_eq!(file_name("Aux . take two"), "Aux_ . take two.lrc");
        assert_eq!(file_name("Prn..."), "Prn_.lrc");
        assert_eq!(file_name("lpt9"), "lpt9_.lrc");
        assert_eq!(file_name("COM0"), "COM0_.lrc");
        assert_eq!(file_name("com\u{b9}"), "com\u{b9}_.lrc");
        assert_eq!(file_name("LPT\u{b3}.x"), "LPT\u{b3}_.x.lrc");
        assert_eq!(file_name("COM10"), "COM10.lrc");
        assert_eq!(file_name("Console"), "Console.lrc");
        // No dot or space before `.lrc`, whatever was cut.
        let cut = file_name(&("x".repeat(118) + " ."));
        assert!(!cut.contains(" .lrc") && !cut.contains("..lrc"), "{cut}");
    }
}
