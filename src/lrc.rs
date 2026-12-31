//! Lyrics as an `.lrc` file (round 186): written from the lyrics on show,
//! and read back into the lyrics editor.
//!
//! What is written is standard LRC: a few tags from the song's own details
//! (`[ti:]`, `[ar:]`, `[al:]`, `[length:]`), then a line each, `[mm:ss.xx]`
//! and its words for a line with a time, the words alone for one without;
//! UTF-8 without a byte-order mark, a line feed after each line.
//!
//! What is read is taken generously: `[mm:ss]`, `[m:ss]`, a tenth, a
//! hundredth or a thousandth of a second, several times before one line's
//! words (a line for each, in order of time), `[offset:±ms]`, the other tags
//! left out, the word times of enhanced LRC (`<mm:ss.xx>`) taken out of the
//! words, a byte-order mark, CRLF; a file with no times at all is lyrics
//! without timing. A time that can't be right is kept as it was written, to
//! be marked by the editor ([`crate::lyrics_edit::check_times`]), never
//! changed.

use crate::lyrics::Lyrics;
use crate::lyrics_edit::{EditLine, format_time, parse_time};

/// The largest file read: far more than the words of any song.
pub const MAX_FILE: usize = 1 << 20;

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

/// `[mm:ss.xx]`, to the nearest hundredth of a second.
fn time_tag(ms: u32) -> String {
    let hundredths = (u64::from(ms) + 5) / 10;
    format!(
        "[{:02}:{:02}.{:02}]",
        hundredths / 6_000,
        hundredths / 100 % 60,
        hundredths % 100
    )
}

/// A name for the file of `title`'s lyrics that Windows (and every other
/// system) takes: no `<>:"/\|?*` or control characters, no name Windows
/// keeps for itself, not ending in a dot or a space, not too long.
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
    let stem = name
        .split('.')
        .next()
        .unwrap_or_default()
        .to_ascii_uppercase();
    let reserved = matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || ((stem.starts_with("COM") || stem.starts_with("LPT"))
            && stem.len() == 4
            && stem.as_bytes()[3].is_ascii_digit());
    if reserved {
        name.push('_');
    }
    format!("{name}.lrc")
}

/// Why a file couldn't be read as lyrics.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ImportError {
    /// Larger than [`MAX_FILE`].
    TooLarge,
    /// Not text: a NUL, or not UTF-8 (nor UTF-16 with its mark).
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
    if bytes.len() > MAX_FILE {
        return Err(ImportError::TooLarge);
    }
    let text = decode(bytes).ok_or(ImportError::NotText)?;
    let mut offset_ms: i64 = 0;
    let mut read: Vec<Read> = Vec::new();
    for raw in text.lines() {
        let raw = raw.trim_end_matches('\r');
        let mut rest = raw.trim_start();
        let mut times: Vec<(Option<i64>, String)> = Vec::new();
        let mut tag_alone = None;
        while let Some(inner) = rest.strip_prefix('[') {
            let Some(end) = inner.find(']') else {
                break;
            };
            let tag = &inner[..end];
            if let Some(time) = time_tag_value(tag) {
                times.push(time);
            } else if times.is_empty() && inner[end + 1..].trim().is_empty() && is_meta(tag) {
                tag_alone = Some(tag);
            } else {
                break;
            }
            rest = &inner[end + 1..];
        }
        if let Some(tag) = tag_alone {
            if let Some((key, value)) = tag.split_once(':')
                && key.trim().eq_ignore_ascii_case("offset")
                && let Some(ms) = parse_offset(value)
            {
                offset_ms = ms;
            }
            continue;
        }
        let words = strip_word_times(rest);
        if times.is_empty() {
            // A blank line without a time is no line.
            if !words.trim().is_empty() {
                read.push(Read {
                    at_ms: None,
                    time: String::new(),
                    text: words.trim().to_owned(),
                });
            }
            continue;
        }
        for (at_ms, written) in times {
            read.push(Read {
                at_ms,
                time: written,
                text: words.trim().to_owned(),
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
            *at_ms -= offset_ms;
            line.time = if *at_ms >= 0 {
                format_time(u32::try_from(*at_ms).unwrap_or(u32::MAX))
            } else {
                format!(
                    "-{}",
                    format_time(u32::try_from(-*at_ms).unwrap_or(u32::MAX))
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
    Ok(keyed
        .into_iter()
        .map(|(_, line)| EditLine {
            time: line.time,
            text: line.text,
            from: None,
        })
        .collect())
}

/// The file's text: UTF-8, a mark before it or not, or UTF-16 with its
/// mark. `None` for anything else, and for text with a NUL in it.
fn decode(bytes: &[u8]) -> Option<String> {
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
    let text = if let Some(rest) = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]) {
        String::from_utf8(rest.to_vec()).ok()?
    } else if let Some(rest) = bytes.strip_prefix(&[0xFF, 0xFE]) {
        utf16(rest, true)?
    } else if let Some(rest) = bytes.strip_prefix(&[0xFE, 0xFF]) {
        utf16(rest, false)?
    } else {
        String::from_utf8(bytes.to_vec()).ok()?
    };
    (!text.contains('\0')).then_some(text)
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
    // `[mm:ss:xx]`, a colon before the hundredths, as some files write.
    let parts: Vec<&str> = body.split(':').collect();
    let normal = if parts.len() == 3 && parts[2].len() == 2 && !body.contains(['.', ',']) {
        format!("{}:{}.{}", parts[0], parts[1], parts[2])
    } else {
        body.to_owned()
    };
    Some((parse_time(&normal).map(i64::from), tag.to_owned()))
}

/// A tag of the file's own, such as `ti:` or `offset:`, on a line alone.
fn is_meta(tag: &str) -> bool {
    let Some((key, _)) = tag.split_once(':') else {
        return false;
    };
    let key = key.trim();
    !key.is_empty()
        && key.len() <= 10
        && (key == "#" || key.chars().all(|char| char.is_ascii_alphabetic()))
}

/// `+500`, `-250`, `500`, in milliseconds.
fn parse_offset(value: &str) -> Option<i64> {
    let value = value.trim();
    let digits = value.strip_prefix('+').unwrap_or(value);
    digits.parse::<i64>().ok()
}

/// The words without enhanced LRC's word times (`<mm:ss.xx>`), with no
/// more than one space where one was.
fn strip_word_times(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    let mut stripped = false;
    while let Some(start) = rest.find('<') {
        let after = &rest[start + 1..];
        match after.find('>') {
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
        let text = "[01:02]a\n[1:03]b\n[01:04.5]c\n[01:05.25]d\n[01:06.125]e\n[01:07:50]f\n[1:01:08.00]g\n";
        assert_eq!(
            lines(text),
            vec![
                pair("1:02.00", "a"),
                pair("1:03.00", "b"),
                pair("1:04.50", "c"),
                pair("1:05.25", "d"),
                pair("1:06.125", "e"),
                pair("1:07.50", "f"),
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
        assert_eq!(parse(&[0xC3, 0x28, b'a']), Err(ImportError::NotText));
        assert_eq!(parse(b"text\0more"), Err(ImportError::NotText));
        assert_eq!(parse(&vec![b'a'; MAX_FILE + 1]), Err(ImportError::TooLarge));
        // UTF-16 with its mark is text.
        let mut utf16 = vec![0xFF, 0xFE];
        for unit in "[00:01.00]Hi".encode_utf16() {
            utf16.extend(unit.to_le_bytes());
        }
        assert_eq!(parse(&utf16).unwrap()[0].text, "Hi");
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
    }
}
