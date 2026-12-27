//! What the app knows about how its last run ended, kept for the next start.
//!
//! A release build aborts on a panic, and on a phone the panic's message goes
//! only to logcat, which nobody using the app can read. The panic hook
//! writes a short report to a file instead ([`panic_report`], [`keep`]); the
//! Android shell adds what the system recorded about the end (a crash in
//! Java or native code, an app that stopped answering). The next start
//! takes the files ([`take`]) and shows the report with a button that copies
//! it.
//!
//! A report is meant to be pasted into a message, so every word that could
//! be private is replaced first ([`redact`]): links, which can carry tokens
//! and codes, long token-shaped words, Spotify URIs and addresses.

use std::fs;
use std::path::{Path, PathBuf};

/// The file the panic hook writes, in the app's state folder.
pub const PANIC_FILE: &str = "last-panic.txt";

/// Beside a desktop's panic log, how much of it the last start had already
/// looked at.
pub const PANIC_SEEN_FILE: &str = "panic-log-seen";

/// The most a report keeps, so a long trace still fits on a screen and in a
/// message.
const MAX_CHARS: usize = 6000;

/// What replaces a private word.
const HIDDEN: &str = "<hidden>";

/// A panic described in a few lines: the version, the thread, the message
/// and where it was raised.
pub fn panic_report(version: &str, thread: Option<&str>, message: &str, location: Option<String>) -> String {
    let mut report = format!("Sirensong {version}\npanic on thread {}\n{message}\n", thread.unwrap_or("unnamed"));
    if let Some(location) = location {
        report.push_str("at ");
        report.push_str(&location);
        report.push('\n');
    }
    report
}

/// The message a panic hook was given, as text.
pub fn panic_message(info: &std::panic::PanicHookInfo<'_>) -> String {
    match info.payload_as_str() {
        Some(message) => message.to_owned(),
        None => "(no message)".to_owned(),
    }
}

/// Writes `report`, made private-safe, to `path`, over an earlier one. For
/// the panic hook, so it does what it can and reports nothing.
pub fn keep(path: &Path, report: &str) {
    let _ = fs::write(path, redact(report));
}

/// The reports left in `files` by the last run, joined and made safe to
/// paste, and removes them, so each is shown once. `None` when there are
/// none.
pub fn take(files: &[PathBuf]) -> Option<String> {
    let mut parts = Vec::new();
    for file in files {
        if let Ok(text) = fs::read_to_string(file) {
            let _ = fs::remove_file(file);
            let text = text.trim();
            if !text.is_empty() {
                parts.push(redact(text));
            }
        }
    }
    if parts.is_empty() {
        return None;
    }
    let mut report = parts.join("\n\n");
    if report.chars().count() > MAX_CHARS {
        report = report.chars().take(MAX_CHARS).collect();
        report.push_str("\n…");
    }
    Some(report)
}

/// What a desktop's panic log (`log`, a line or so per panic, kept for bug
/// reports) gained since the last start looked, made safe to paste, its
/// newest part when long. `seen` remembers how far the log had been read, so
/// each panic is shown once; the log itself is left as it is. The first look
/// only remembers, so panics from before this notice existed are not shown.
pub fn take_new_panics(log: &Path, seen: &Path) -> Option<String> {
    let text = fs::read(log).unwrap_or_default();
    let before = fs::read_to_string(seen)
        .ok()
        .and_then(|seen| seen.trim().parse::<usize>().ok());
    let _ = fs::write(seen, text.len().to_string());
    // A log shorter than before was started again: all of it is new.
    let from = before?;
    let from = if from > text.len() { 0 } else { from };
    let new = String::from_utf8_lossy(&text[from..]);
    let new = new.trim();
    if new.is_empty() {
        return None;
    }
    let mut report = redact(new);
    let count = report.chars().count();
    if count > MAX_CHARS {
        report = format!(
            "…\n{}",
            report.chars().skip(count - MAX_CHARS).collect::<String>()
        );
    }
    Some(report)
}

/// `text` with every private-looking word replaced, line by line, so a
/// trace keeps its shape.
pub fn redact(text: &str) -> String {
    text.lines()
        .map(|line| {
            let indent = &line[..line.len() - line.trim_start().len()];
            let words = fastframe_log::redact::words(line, private)
                .replace(fastframe_log::redact::LINK, HIDDEN);
            format!("{indent}{words}")
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// Whether a word could carry something private: a link (which can hold a
/// token or a sign-in code), a query value, a Spotify URI, an address, or a
/// long run of letters and digits shaped like a token or an id.
fn private(word: &str) -> bool {
    let lower = word.to_ascii_lowercase();
    fastframe_log::redact::is_link(word)
        || word.contains('@')
        || lower.contains("spotify:")
        || lower.contains("code=")
        || lower.contains("token=")
        || lower.contains("state=")
        || word
            .split(|c: char| !c.is_ascii_alphanumeric())
            .any(|run| run.len() >= 20 && run.bytes().any(|b| b.is_ascii_digit()) && run.bytes().any(|b| b.is_ascii_alphabetic()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn private_words_are_hidden_and_lines_kept() {
        let text = "panic on thread backend\n  connect failed for https://example.invalid/x?code=abc\n  token=12345 for spotify:track:4uLU6hMCjMI75M1A2tKUQC\n  at src/backend.rs:120:5 (someone@example.org)\n  id 0a1b2c3d4e5f6a7b8c9d0e1f";
        let safe = redact(text);
        assert_eq!(
            safe,
            "panic on thread backend\n  connect failed for <hidden>\n  <hidden> for <hidden>\n  at src/backend.rs:120:5 <hidden>\n  id <hidden>"
        );
    }

    #[test]
    fn ordinary_words_stay() {
        let text = "called `Option::unwrap()` on a `None` value\nat src/ui/phone/panes.rs:88:14 sirensong_android::background";
        assert_eq!(redact(text), text);
    }

    #[test]
    fn reports_are_taken_once_and_joined() {
        let dir = std::env::temp_dir().join(format!("crash-report-test-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let panic = dir.join(PANIC_FILE);
        let exit = dir.join("last-exit.txt");
        let missing = dir.join("missing.txt");
        keep(&panic, &panic_report("0.131.0", Some("main"), "boom at https://example.invalid/?code=1", Some("src/a.rs:1:2".into())));
        fs::write(&exit, "Android: crash (native)\n").unwrap();
        let report = take(&[panic.clone(), exit.clone(), missing]).unwrap();
        assert_eq!(
            report,
            "Sirensong 0.131.0\npanic on thread main\nboom at <hidden>\nat src/a.rs:1:2\n\nAndroid: crash (native)"
        );
        assert!(!panic.exists() && !exit.exists());
        assert_eq!(take(&[panic, exit]), None);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_desktop_panic_is_shown_once_and_the_log_kept() {
        let dir = std::env::temp_dir().join(format!("crash-report-desktop-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let log = dir.join("panic.log");
        let seen = dir.join(PANIC_SEEN_FILE);
        fs::write(&log, "an old panic\n").unwrap();
        // The first look only remembers.
        assert_eq!(take_new_panics(&log, &seen), None);
        assert_eq!(take_new_panics(&log, &seen), None);
        let mut text = fs::read_to_string(&log).unwrap();
        text.push_str("panicked at src/a.rs:1:2: boom for someone@example.org\n");
        fs::write(&log, &text).unwrap();
        assert_eq!(
            take_new_panics(&log, &seen).as_deref(),
            Some("panicked at src/a.rs:1:2: boom for <hidden>")
        );
        assert_eq!(take_new_panics(&log, &seen), None);
        assert_eq!(fs::read_to_string(&log).unwrap(), text, "the log stays");
        // A log started again is new from its start.
        fs::write(&log, "fresh\n").unwrap();
        assert_eq!(take_new_panics(&log, &seen).as_deref(), Some("fresh"));
        // No log at all is no panic.
        let _ = fs::remove_file(&log);
        assert_eq!(take_new_panics(&log, &seen), None);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_long_report_is_cut() {
        let dir = std::env::temp_dir().join(format!("crash-report-long-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let file = dir.join(PANIC_FILE);
        fs::write(&file, "word ".repeat(3000)).unwrap();
        let report = take(&[file]).unwrap();
        assert!(report.chars().count() <= MAX_CHARS + 2);
        assert!(report.ends_with('…'));
        let _ = fs::remove_dir_all(&dir);
    }
}
