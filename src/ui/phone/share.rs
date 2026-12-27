//! Spotify links shared with the phone app: Android's share sheet hands
//! over text such as "Song by Artist https://open.spotify.com/track/…",
//! and a tapped web link arrives as the link alone.

use std::sync::Mutex;

/// The last link shared and not yet opened.
static SHARED: Mutex<Option<String>> = Mutex::new(None);

/// The canonical URI of the first Spotify link in `text`, as
/// [`crate::link::parse`] makes it, or `None` when there is none.
pub fn link_in(text: &str) -> Option<String> {
    crate::link::parse(text).or_else(|| {
        text.split(|c: char| c.is_whitespace() || matches!(c, '<' | '>' | '"' | '(' | ')'))
            .find_map(crate::link::parse)
    })
}

/// Keeps the link in `text` for the next frame, replacing one not yet
/// opened. Returns whether there was one.
pub fn receive(text: &str) -> bool {
    let Some(uri) = link_in(text) else {
        return false;
    };
    *SHARED.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = Some(uri);
    true
}

/// The link shared since the last frame, if any.
pub fn take() -> Option<String> {
    SHARED
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .take()
}

#[cfg(test)]
mod tests {
    use super::*;

    const ID: &str = "4uLU6hMCjMI75M1A2tKUQC";

    #[test]
    fn a_link_is_found_in_what_spotify_shares() {
        let uri = format!("spotify:track:{ID}");
        for text in [
            format!("https://open.spotify.com/track/{ID}?si=abc123"),
            format!("Never Gonna Give You Up by Rick Astley\nhttps://open.spotify.com/track/{ID}?si=abc"),
            format!("Listen: <https://open.spotify.com/intl-de/track/{ID}>"),
            format!("(spotify:track:{ID})"),
        ] {
            assert_eq!(link_in(&text).as_deref(), Some(uri.as_str()), "{text}");
        }
        assert_eq!(
            link_in(&format!("a playlist https://open.spotify.com/playlist/{ID}")).as_deref(),
            Some(format!("spotify:playlist:{ID}").as_str())
        );
    }

    #[test]
    fn text_without_a_link_opens_nothing() {
        for text in ["", "hello there", "https://example.com/track/abc"] {
            assert_eq!(link_in(text), None, "{text}");
        }
    }

    #[test]
    fn a_shared_link_is_opened_once() {
        assert!(!receive("nothing to open"));
        assert!(receive(&format!("https://open.spotify.com/album/{ID}")));
        assert_eq!(take().as_deref(), Some(format!("spotify:album:{ID}").as_str()));
        assert_eq!(take(), None);
    }
}
