/// What the login packet's system information and the HTTP user agent say
/// in place of a library name and revision: the same for every copy.
pub const VERSION_STRING: &str = "PC desktop";

/// The operating system the client token request names, the same for every
/// copy whatever the computer runs.
pub const GENERIC_WINDOWS_VERSION: i32 = 10;
pub const GENERIC_WINDOWS_BUILD: i32 = 26100;
pub const GENERIC_MACOS_VERSION: &str = "15.5";
pub const GENERIC_LINUX_RELEASE: &str = "6.8.0";
pub const GENERIC_LINUX_VERSION: &str = "24.04";

/// Librespot crate version.
pub const SEMVER: &str = env!("CARGO_PKG_VERSION");

/// The protocol version of the Spotify desktop client.
pub const SPOTIFY_VERSION: u64 = 124200290;

/// The semantic version of the Spotify desktop client.
pub const SPOTIFY_SEMANTIC_VERSION: &str = "1.2.52.442";

/// `property_set_id` related to desktop version 1.2.52.442
pub const SPOTIFY_PROPERTY_SET_ID: &str = "b4c7e4b5835079ed94391b2e65fca0fdba65eb50";

/// The protocol version of the Spotify mobile app.
pub const SPOTIFY_MOBILE_VERSION: &str = "8.9.82.620";

/// `property_set_id` related to mobile version 8.9.82.620
pub const SPOTIFY_MOBILE_PROPERTY_SET_ID: &str =
    "5ec87c2cc32e7c509703582cfaaa3c7ad253129d5701127c1f5eab5c9531736c";

/// The general spirc version
pub const SPOTIFY_SPIRC_VERSION: &str = "3.2.6";

/// The user agent to fall back to, if one could not be determined dynamically.
pub const FALLBACK_USER_AGENT: &str = "Spotify/124200290 Linux/0 (PC desktop)";

pub fn spotify_version() -> String {
    match crate::config::OS {
        "android" | "ios" => SPOTIFY_MOBILE_VERSION.to_owned(),
        _ => SPOTIFY_VERSION.to_string(),
    }
}

pub fn spotify_semantic_version() -> String {
    match crate::config::OS {
        "android" | "ios" => SPOTIFY_MOBILE_VERSION.to_owned(),
        _ => SPOTIFY_SEMANTIC_VERSION.to_string(),
    }
}
