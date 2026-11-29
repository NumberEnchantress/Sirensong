//! The app's log in logcat, with what the listener plays cut out.
//!
//! logcat is a diagnostic log any debugging tool can read. librespot names
//! songs and the account, so for its crates only a warning's or error's
//! place is shown. Every other line has its Spotify URIs (`spotify:...`) and
//! the paths of its web addresses cut out. A title or name in free text
//! cannot be recognised: do not log one. The app's own files (history,
//! caches) are not affected.

use log::{LevelFilter, Log, Metadata, Record};

/// What logcat shows of the app's own crates and the rest.
const LEVEL: LevelFilter = LevelFilter::Info;
/// librespot's crates name songs and the account at Info.
const LIBRESPOT_LEVEL: LevelFilter = LevelFilter::Warn;

struct Logcat {
    inner: android_logger::AndroidLogger,
}

/// Sends `log` records to logcat under the tag `sirensong`, scrubbed.
pub fn init() {
    let inner = android_logger::AndroidLogger::new(
        android_logger::Config::default()
            .with_max_level(LEVEL)
            .with_tag("sirensong"),
    );
    let logger: &'static Logcat = Box::leak(Box::new(Logcat { inner }));
    if log::set_logger(logger).is_ok() {
        log::set_max_level(LEVEL);
    }
}

fn allowed(metadata: &Metadata) -> bool {
    let level = if metadata.target().starts_with("librespot") {
        LIBRESPOT_LEVEL
    } else {
        LEVEL
    };
    metadata.level() <= level
}

impl Log for Logcat {
    fn enabled(&self, metadata: &Metadata) -> bool {
        allowed(metadata) && self.inner.enabled(metadata)
    }

    fn log(&self, record: &Record) {
        if !allowed(record.metadata()) {
            return;
        }
        // librespot's warnings and errors can hold a username, an `hm://`
        // URI or a whole context; where they came from is enough.
        let text = if record.target().starts_with("librespot") {
            format!("message withheld (line {})", record.line().unwrap_or(0))
        } else {
            scrub(&record.args().to_string())
        };
        self.inner.log(
            &Record::builder()
                .args(format_args!("{text}"))
                .level(record.level())
                .target(record.target())
                .module_path(record.module_path())
                .file(record.file())
                .line(record.line())
                .build(),
        );
    }

    fn flush(&self) {
        self.inner.flush();
    }
}

/// `text` with each Spotify URI reduced to `spotify:…` and each web
/// address to its scheme and host.
fn scrub(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some((start, kind)) = next_mark(rest) {
        out.push_str(&rest[..start]);
        let mark = &rest[start..];
        match kind {
            Mark::Uri => {
                let end = "spotify:".len()
                    + mark["spotify:".len()..]
                        .find(|c: char| {
                            !(c.is_ascii_alphanumeric() || matches!(c, ':' | '_' | '-' | '%' | '.'))
                        })
                        .unwrap_or(mark.len() - "spotify:".len());
                out.push_str("spotify:…");
                rest = &mark[end..];
            }
            Mark::Url => {
                let after_scheme = mark.find("://").map_or(0, |at| at + 3);
                let end = mark
                    .find(|c: char| c.is_whitespace() || matches!(c, '"' | '\'' | '<' | '>' | ')'))
                    .unwrap_or(mark.len());
                let host_end = mark[after_scheme..end]
                    .find(['/', '?', '#'])
                    .map_or(end, |at| after_scheme + at);
                out.push_str(&mark[..host_end]);
                if host_end < end {
                    out.push_str("/…");
                }
                rest = &mark[end..];
            }
        }
    }
    out.push_str(rest);
    out
}

#[derive(Clone, Copy)]
enum Mark {
    Uri,
    Url,
}

/// Where the next Spotify URI or web address in `text` starts.
fn next_mark(text: &str) -> Option<(usize, Mark)> {
    [
        ("spotify:", Mark::Uri),
        ("https://", Mark::Url),
        ("http://", Mark::Url),
    ]
    .into_iter()
    .filter_map(|(prefix, mark)| text.find(prefix).map(|at| (at, mark)))
    .min_by_key(|(at, _)| *at)
}
