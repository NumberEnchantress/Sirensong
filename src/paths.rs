//! Where Sirensong keeps its files.
//!
//! Configuration, durable non-secret state, and disposable caches live in the
//! platform's conventional directories, or, for a copy started from the
//! portable Windows zip, in `sirensong-data` next to the executable (#703).
//! The plain download, `Sirensong-windows-x64.exe`, marks its folder at its
//! first start so that it can update itself, and keeps its files in the
//! per-user folders all the same ([`PLAIN_FILE`]).
//! The first start under the name Sirensong brings over the folders kept
//! under the old name, Spotifast.
//! Spotify grants use the platform store; the token paths below are retained
//! only for migration and sign-out cleanup.

use std::path::{Path, PathBuf};

/// Where Sirensong's folders are: the per-user folders, or a portable copy's
/// own. A new portable folder copies the per-user settings and state, except
/// the single-instance files a running installed copy holds locked and the
/// logs of its runs.
const FOLDERS: fastframe_dirs::App = fastframe_dirs::App {
    not_copied: &[
        "instance",
        "sirensong.log",
        "sirensong.1.log",
        "panic.log",
        "local-files",
    ],
    ..fastframe_dirs::App::new("sirensong", "me", "paolino", "sirensong")
};

/// The folders kept under the old name, Spotifast, which the first start
/// as Sirensong brings over.
const SPOTIFAST: fastframe_dirs::App =
    fastframe_dirs::App::new("spotifast", "me", "paolino", "spotifast");

/// What a folder holds that is never brought over: a running copy's lock,
/// and the logs of past runs.
const NOT_MIGRATED: &[&str] = &[
    "instance",
    "spotifast.log",
    "spotifast.1.log",
    "sirensong.log",
    "sirensong.1.log",
    "panic.log",
    MIGRATED,
    MIGRATING,
];

#[derive(Clone, Debug)]
pub struct AppDirs {
    pub config: PathBuf,
    pub state: PathBuf,
    pub cache: PathBuf,
}

impl From<fastframe_dirs::Dirs> for AppDirs {
    fn from(dirs: fastframe_dirs::Dirs) -> Self {
        Self {
            config: dirs.config,
            state: dirs.state,
            cache: dirs.cache,
        }
    }
}

/// The folders [`AppDirs::discover`] chose, and what to log about them once
/// logging has started.
pub struct Found {
    pub dirs: AppDirs,
    /// Whether `dirs` is a portable copy's own folder.
    portable: bool,
    lines: Vec<(log::Level, String)>,
}

impl Found {
    /// Folders chosen elsewhere, such as a demo's, with nothing to log.
    pub fn given(dirs: AppDirs) -> Self {
        Self {
            dirs,
            portable: false,
            lines: Vec::new(),
        }
    }

    /// Where eframe remembers the main window: in a portable copy's own
    /// folder, or in eframe's per-user one (#1144).
    pub fn window_file(&self) -> Option<PathBuf> {
        if self.portable {
            Some(self.dirs.portable_window_file())
        } else {
            installed_window_file()
        }
    }

    pub fn log(&self) {
        for (level, line) in &self.lines {
            log::log!(*level, "{line}");
        }
    }
}

impl AppDirs {
    /// The folders this copy uses: a portable copy's own, made the first
    /// time from the per-user ones, or the per-user ones. Call it once this
    /// process is the running copy, before the window opens.
    pub fn discover() -> Found {
        let plain = mark_plain_download();
        let migrated = migrate_from_spotifast();
        let found = if is_plain_download() {
            // A plain download keeps its settings where an installed copy
            // does: its portable marker is only for the updater.
            fastframe_dirs::Discovery {
                dirs: FOLDERS.installed(),
                mode: fastframe_dirs::Mode::Installed,
            }
        } else {
            FOLDERS.discover(|copy, from| {
                // The copy starts with the sign-in it was made from, under
                // credential entries of its own.
                crate::credentials::adopt_profile(&copy.state, &from.state)
            })
        };
        let dirs = found.dirs.map_or_else(Self::fallback, Self::from);
        let mut lines: Vec<_> = plain.into_iter().collect();
        lines.extend(describe(&dirs, &found.mode));
        lines.extend(migrated);
        let portable = matches!(found.mode, fastframe_dirs::Mode::Portable { .. });
        if portable {
            // The per-user file may be an installed copy's, so it stays.
            if let Some(from) = installed_window_file()
                && let Err(error) = adopt_window_file(&from, &dirs.portable_window_file())
            {
                lines.push((
                    log::Level::Warn,
                    format!("unable to copy {}: {error}", from.display()),
                ));
            }
            // Its sign-in follows the folder when it moves to another drive.
            if let Err(error) = crate::credentials::keep_profile(&dirs.state) {
                lines.push((
                    log::Level::Warn,
                    format!("unable to record the portable credential profile: {error}"),
                ));
            }
        }
        Found {
            dirs,
            portable,
            lines,
        }
    }

    /// The per-user folders, which an installed copy uses whether or not
    /// this copy is portable.
    pub fn installed() -> Self {
        FOLDERS.installed().map_or_else(Self::fallback, Self::from)
    }

    /// The single-instance slot's scope for a portable copy, so it never
    /// hands its launches to an installed copy, or to a portable copy in
    /// another folder, which keep other settings.
    pub fn instance_scope() -> Option<String> {
        if is_plain_download() {
            // Same settings as an installed copy, so the same instance.
            return None;
        }
        FOLDERS.portable().instance_scope()
    }

    /// No home folder at all: the current directory.
    fn fallback() -> Self {
        let fallback = std::env::current_dir().unwrap_or_default();
        Self {
            config: fallback.join("sirensong-config"),
            state: fallback.join("sirensong-state"),
            cache: fallback.join("sirensong-cache"),
        }
    }

    /// What eframe remembers about a portable copy's main window.
    fn portable_window_file(&self) -> PathBuf {
        self.state.join("app.ron")
    }

    pub fn settings_file(&self) -> PathBuf {
        self.config.join("settings.json")
    }

    /// Winamp skins the listener has added, as `.wsz` files or folders.
    pub fn skins_dir(&self) -> PathBuf {
        self.config.join("skins")
    }

    /// Transcripts timed word by word, made on this computer for local
    /// songs: `<file name>.<bytes>.lyrics.json`, never beside the songs.
    pub fn transcripts_dir(&self) -> PathBuf {
        self.config.join("transcripts")
    }

    /// MilkDrop presets, as `.milk` files, in folders or not, with any
    /// textures they use in a `textures` folder inside.
    pub fn milkdrop_dir(&self) -> PathBuf {
        self.config.join("milkdrop")
    }

    pub fn session_file(&self) -> PathBuf {
        self.state.join("session.json")
    }

    /// What was played here, which Spotify never hears about and so
    /// cannot tell us later. See [`crate::history`].
    pub fn history_file(&self) -> PathBuf {
        self.state.join("history.json")
    }

    /// Until when Spotify said each sign-in's requests must wait, so a
    /// restart does not spend requests finding out again.
    pub fn quota_hold_file(&self) -> PathBuf {
        self.state.join("quota-hold.json")
    }

    /// How many requests of each kind Spotify was sent, and never what they
    /// were for. See [`crate::api::counts`].
    pub fn request_counts_file(&self) -> PathBuf {
        self.state.join("request-counts.jsonl")
    }

    /// The search log, kept only while Keep a search log is on.
    pub fn search_log_file(&self) -> PathBuf {
        self.state.join("search-log.json")
    }

    /// Older plays, kept with Keep every play, in files of their own. See
    /// [`crate::history`].
    pub fn plays_dir(&self) -> PathBuf {
        self.state.join("plays")
    }

    pub fn shared_web_token_file(&self) -> PathBuf {
        self.state.join("shared_web_api_token.json")
    }

    pub fn personal_web_token_file(&self) -> PathBuf {
        self.state.join("personal_web_api_token.json")
    }

    pub fn legacy_web_token_file(&self) -> PathBuf {
        self.state.join("web_api_token.json")
    }

    /// The log of the current run, replaced at every start.
    pub fn log_file(&self) -> PathBuf {
        self.state.join("sirensong.log")
    }

    /// Where a panic is recorded before the process dies of it.
    pub fn panic_log(&self) -> PathBuf {
        self.state.join("panic.log")
    }

    pub fn credentials_dir(&self) -> PathBuf {
        self.state.join("credentials")
    }

    /// Optional proxy password, owner-only, never written to settings.json.
    pub fn proxy_secret_file(&self) -> PathBuf {
        self.state.join("proxy_password")
    }

    pub fn volume_dir(&self) -> PathBuf {
        self.state.join("volume")
    }

    /// Copies of the songs added to local files one at a time.
    pub fn added_songs_dir(&self) -> PathBuf {
        self.state.join("local-files")
    }

    pub fn audio_cache_dir(&self) -> PathBuf {
        self.cache.join("audio")
    }

    pub fn art_cache_dir(&self) -> PathBuf {
        self.cache.join("art")
    }

    /// Pictures of the installed skins, for their cards in Settings.
    pub fn skin_preview_dir(&self) -> PathBuf {
        self.cache.join("skin-previews")
    }

    pub fn lyrics_cache_dir(&self) -> PathBuf {
        self.cache.join("lyrics")
    }

    /// The seek bar's waveforms, a small file a song.
    pub fn waveform_cache_dir(&self) -> PathBuf {
        self.cache.join("waveforms")
    }

    /// Song details and likes kept by Keep on this computer, a file an account.
    pub fn kept_dir(&self) -> PathBuf {
        self.cache.join("kept")
    }

    pub fn playlist_cache_dir(&self) -> PathBuf {
        self.cache.join("playlists")
    }

    pub fn account_playlist_cache_dir(&self, account_id: &str) -> PathBuf {
        self.playlist_cache_dir().join(path_component(account_id))
    }

    /// Where one playlist's pages are kept for an account.
    pub fn playlist_cache_file(&self, account_id: &str, playlist_id: &str) -> PathBuf {
        self.account_playlist_cache_dir(account_id)
            .join(format!("{}.json", path_component(playlist_id)))
    }

    pub fn liked_songs_cache_file(&self, account_id: &str) -> PathBuf {
        self.cache
            .join("liked-songs")
            .join(account_file_name(account_id))
    }

    /// Copies of playlists an account deleted or took out of its library,
    /// a folder an account. They are kept through signing out.
    pub fn recycle_bin_dir(&self, account_id: &str) -> PathBuf {
        self.recycle_bin_root().join(path_component(account_id))
    }

    /// The folder holding every account's recycling bin folder.
    pub fn recycle_bin_root(&self) -> PathBuf {
        self.state.join("recycle-bin")
    }

    /// Pictures given to folders, one PNG a folder by its id (round 182).
    /// State, not cache: they are the user's own and must not be cleared.
    pub fn folder_pictures_dir(&self) -> PathBuf {
        self.state.join("folder-pictures")
    }

    /// Lyrics edited by hand, a file a song (round 184). State, not cache:
    /// they are the user's own, apart from the lyrics cache.
    pub fn lyrics_edits_dir(&self) -> PathBuf {
        self.state.join("lyrics-edits")
    }

    /// The account's last playlist list, shown while it is read again.
    pub fn library_cache_file(&self, account_id: &str) -> PathBuf {
        self.cache
            .join("library")
            .join(account_file_name(account_id))
    }

    /// The account's last Home shelves, shown while Home is read again.
    pub fn home_cache_file(&self, account_id: &str) -> PathBuf {
        self.cache.join("home").join(account_file_name(account_id))
    }

    /// The account snapshots the backend writes as it goes: the playlist
    /// list, Home and Liked Songs.
    pub fn account_snapshot_dirs(&self) -> [PathBuf; 3] {
        [
            self.cache.join("library"),
            self.cache.join("home"),
            self.cache.join("liked-songs"),
        ]
    }

    /// Every cache that holds an account's library: the playlist pages and
    /// the snapshots. Signing out removes them all.
    pub fn account_cache_dirs(&self) -> [PathBuf; 4] {
        let [library, home, liked] = self.account_snapshot_dirs();
        [self.playlist_cache_dir(), library, home, liked]
    }

    pub fn ensure(&self) -> std::io::Result<()> {
        for dir in [&self.config, &self.state, &self.cache] {
            std::fs::create_dir_all(dir)?;
        }
        Ok(())
    }
}

/// A Spotify id as one file or folder name. Playlist ids and most account
/// ids are plain letters and digits and keep their name, so caches written
/// before stay found; anything else, such as the `|-|shadow|-|` username
/// Windows refuses as a folder (#1233), is hex encoded behind a `~`, which
/// no plain id contains.
pub(crate) fn path_component(id: &str) -> String {
    let plain = !id.is_empty()
        && !id.starts_with('.')
        && id
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b'-'));
    if plain {
        return id.to_string();
    }
    let hex: String = id.bytes().map(|byte| format!("{byte:02x}")).collect();
    format!("~{hex}")
}

/// One account's JSON file name. Hex encoding also keeps unusual account
/// IDs within the cache root.
fn account_file_name(account_id: &str) -> String {
    let account: String = account_id
        .bytes()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    format!("{account}.json")
}

/// Brings the folders kept as Spotifast over to Sirensong's on the first
/// start under the new name, for an installed copy: settings and state are
/// copied, so the old copy still works, the sign-in with them, and the cache
/// is moved. The window's place and the start at login follow. Runs before
/// the window opens.
fn migrate_from_spotifast() -> Vec<(log::Level, String)> {
    if !is_plain_download() && FOLDERS.portable().folder().is_some() {
        return Vec::new();
    }
    let (Some(old), Some(new)) = (SPOTIFAST.installed(), FOLDERS.installed()) else {
        return Vec::new();
    };
    let new = AppDirs::from(new);
    let lines = migrate_folders(&AppDirs::from(old), &new);
    if lines.is_empty() || !new.state.join(MIGRATED).is_file() {
        return lines;
    }
    // Where the window was.
    if let (Some(old), Some(new)) = (
        eframe::storage_dir("spotifast"),
        eframe::storage_dir("sirensong"),
    ) {
        let (old, new) = (old.join("app.ron"), new.join("app.ron"));
        if old.is_file() && !new.exists() {
            let _ = std::fs::create_dir_all(new.parent().unwrap_or(&new));
            let _ = std::fs::copy(old, new);
        }
    }
    // Only Windows adds to them below.
    #[cfg_attr(not(windows), allow(unused_mut))]
    let mut lines = lines;
    // Starting at login. Windows names the registration by the name shown,
    // so it moves from Spotifast's to Sirensong's.
    #[cfg(windows)]
    {
        let old = fastframe_autostart::Autostart::new("spotifast", "Spotifast");
        if let Some(start) = old.state().start() {
            lines.push(
                match crate::backend::autostart()
                    .set(Some(start))
                    .and_then(|_| old.set(None))
                {
                    Ok(_) => (log::Level::Info, "moved the start at login".to_string()),
                    Err(error) => (
                        log::Level::Warn,
                        format!("unable to move the start at login: {error}"),
                    ),
                },
            );
        }
    }
    // On Linux the entry keeps its name but starts the renamed program. In a
    // Flatpak the portal may ask the person first, so it is left to them.
    #[cfg(target_os = "linux")]
    if std::env::var_os("FLATPAK_ID").is_none() {
        let autostart = crate::backend::autostart();
        if let Some(start) = autostart.state().start() {
            lines.push(match autostart.set(Some(start)) {
                Ok(_) => (
                    log::Level::Info,
                    "pointed the start at login at sirensong".to_string(),
                ),
                Err(error) => (
                    log::Level::Warn,
                    format!("unable to point the start at login at sirensong: {error}"),
                ),
            });
        }
    }
    lines
}

/// Written in the new state folder once Spotifast's folders are brought
/// over, or once Sirensong's folders are found to be its own: from then
/// on, nothing of Spotifast's is brought over again.
const MIGRATED: &str = "migrated-from-spotifast";

/// Written in the new state folder while folders are being brought over; a
/// start that finds it tries again.
const MIGRATING: &str = "migrating-from-spotifast";

/// Copies `old`'s config and state into `new`'s and moves its cache, unless
/// that was done before: what was done, as log lines, or nothing.
///
/// Everything is copied beside its place first, and only then moved in, so a
/// copy that fails (a full disk) changes nothing. A move that stops part way
/// is finished by the next start, which replaces what it finds. The
/// migration counts as done only once both folders are in.
fn migrate_folders(old: &AppDirs, new: &AppDirs) -> Vec<(log::Level, String)> {
    let mut lines = Vec::new();
    if new.state.join(MIGRATED).exists() {
        return lines;
    }
    // Nothing of Spotifast's to bring over, or Sirensong's folders already
    // hold its own (a first start with no Spotifast, used since): they stay
    // Sirensong's for good, whatever appears later.
    let unfinished = new.state.join(MIGRATING).exists();
    if !(old.config.is_dir() || old.state.is_dir())
        || (!unfinished && !(unused(&new.config) && unused(&new.state)))
    {
        let _ = std::fs::create_dir_all(&new.state)
            .and_then(|()| std::fs::write(new.state.join(MIGRATED), ""));
        return lines;
    }
    // Grants are saved under a profile named after the state folder's path
    // unless the folder records one: the old folder records its own, and
    // the copy carries it, so the sign-in comes along.
    if old.state.is_dir()
        && let Err(error) = crate::credentials::keep_profile(&old.state)
    {
        lines.push((
            log::Level::Warn,
            format!(
                "not bringing over the Spotifast folders, as the sign-in would not follow: {error}"
            ),
        ));
        return lines;
    }
    // Each folder once: macOS keeps settings and state in one.
    let mut pairs: Vec<(&Path, &Path)> = Vec::new();
    for (from, to) in [(&old.config, &new.config), (&old.state, &new.state)] {
        if from.is_dir() && !pairs.iter().any(|(_, seen)| *seen == to.as_path()) {
            pairs.push((from, to));
        }
    }
    let clean = |pairs: &[(&Path, &Path)]| {
        for (_, to) in pairs {
            let _ = std::fs::remove_dir_all(partial(to));
        }
    };
    clean(&pairs);
    // Noted before anything is copied: a start after a failed attempt, even
    // one that left the folders as they were, tries again rather than take
    // what that start wrote for Sirensong's own.
    if let Err(error) = std::fs::create_dir_all(&new.state)
        .and_then(|()| std::fs::write(new.state.join(MIGRATING), ""))
    {
        lines.push((
            log::Level::Warn,
            format!("unable to start bringing over the Spotifast folders: {error}"),
        ));
        return lines;
    }
    if let Err(error) = pairs
        .iter()
        .try_for_each(|(from, to)| copy_tree(from, &partial(to), true))
    {
        clean(&pairs);
        lines.push((
            log::Level::Warn,
            format!("unable to copy the Spotifast folders; trying again next start: {error}"),
        ));
        return lines;
    }
    for (from, to) in &pairs {
        if let Err(error) = move_in(&partial(to), to) {
            clean(&pairs);
            lines.push((
                log::Level::Warn,
                format!(
                    "unable to bring over {}; trying again next start: {error}",
                    from.display()
                ),
            ));
            return lines;
        }
        lines.push((
            log::Level::Info,
            format!("brought over {} to {}", from.display(), to.display()),
        ));
    }
    clean(&pairs);
    rename_default_device(&new.config.join("settings.json"));
    match std::fs::write(new.state.join(MIGRATED), "") {
        Ok(()) => {
            let _ = std::fs::remove_file(new.state.join(MIGRATING));
        }
        Err(error) => lines.push((
            log::Level::Warn,
            format!("unable to note that the Spotifast folders were brought over: {error}"),
        )),
    }
    if old.cache.is_dir() && unused(&new.cache) {
        let moved =
            std::fs::create_dir_all(new.cache.parent().unwrap_or(&new.cache)).and_then(|()| {
                let _ = std::fs::remove_dir(&new.cache);
                std::fs::rename(&old.cache, &new.cache)
            });
        lines.push(match moved {
            Ok(()) => (
                log::Level::Info,
                format!("moved the cache to {}", new.cache.display()),
            ),
            // Held open by a running Spotifast, say: the cache fills again.
            Err(error) => (
                log::Level::Info,
                format!("left the cache in {}: {error}", old.cache.display()),
            ),
        });
    }
    lines
}

/// The folder beside `to` that a copy is made in before it is moved in.
fn partial(to: &Path) -> PathBuf {
    let mut name = to.file_name().unwrap_or_default().to_os_string();
    name.push(".partial");
    to.with_file_name(name)
}

/// Moves what `partial` holds into `to`, replacing what an unfinished
/// earlier attempt, or a start in between, put there.
fn move_in(partial: &Path, to: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    for entry in std::fs::read_dir(partial)? {
        let entry = entry?;
        let target = to.join(entry.file_name());
        if target.is_dir() {
            std::fs::remove_dir_all(&target)?;
        } else if target.symlink_metadata().is_ok() {
            std::fs::remove_file(&target)?;
        }
        std::fs::rename(entry.path(), &target)?;
    }
    Ok(())
}

/// The Connect device name Spotifast gave by default becomes Sirensong's; a
/// name of your own stays.
fn rename_default_device(settings: &Path) {
    let Ok(text) = std::fs::read_to_string(settings) else {
        return;
    };
    let Ok(mut value) =
        serde_json::from_str::<serde_json::Value>(text.strip_prefix('\u{feff}').unwrap_or(&text))
    else {
        return;
    };
    if value.get("device_name").and_then(serde_json::Value::as_str) != Some("Spotifast") {
        return;
    }
    value["device_name"] = "Sirensong".into();
    if let Ok(text) = serde_json::to_string_pretty(&value) {
        let _ = std::fs::write(settings, text);
    }
}

/// Whether a folder is missing, or holds only what is never brought over
/// (the single-instance lock is made before the folders are found).
fn unused(folder: &Path) -> bool {
    std::fs::read_dir(folder).map_or(true, |entries| {
        entries.flatten().all(|entry| {
            NOT_MIGRATED
                .iter()
                .any(|name| entry.file_name() == std::ffi::OsStr::new(name))
                // Omarchy's theme hook can write its palette before the
                // first start.
                || (entry.file_name() == "themes" && only_omarchy(&entry.path()))
        })
    })
}

/// Whether a themes folder holds nothing but what Omarchy's hook writes.
fn only_omarchy(themes: &Path) -> bool {
    std::fs::read_dir(themes).is_ok_and(|entries| {
        entries.flatten().all(|entry| {
            let name = entry.file_name();
            let name = name.to_string_lossy();
            name == "omarchy.json" || name.starts_with(".omarchy.")
        })
    })
}

/// Copies `from` into `to`, following links, so a settings file or themes
/// folder linked from elsewhere comes along as what it holds.
fn copy_tree(from: &Path, to: &Path, top: bool) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    for entry in std::fs::read_dir(from)? {
        let entry = entry?;
        if top
            && NOT_MIGRATED
                .iter()
                .any(|name| entry.file_name() == std::ffi::OsStr::new(name))
        {
            continue;
        }
        // A link to nothing is left behind.
        let Ok(metadata) = std::fs::metadata(entry.path()) else {
            continue;
        };
        let target = to.join(entry.file_name());
        if metadata.is_dir() {
            copy_tree(&entry.path(), &target, false)?;
        } else if metadata.is_file() {
            std::fs::copy(entry.path(), &target)?;
        }
    }
    Ok(())
}

/// What eframe remembers about the main window, in the folder it picks
/// itself, which on Windows is `%APPDATA%\sirensong\data`.
pub fn installed_window_file() -> Option<PathBuf> {
    eframe::storage_dir("sirensong").map(|dir| dir.join("app.ron"))
}

/// Gives a portable copy that has no window file yet a copy of `from`, so
/// the window opens as it was left. Later runs keep their own.
fn adopt_window_file(from: &Path, to: &Path) -> std::io::Result<()> {
    if to.exists() {
        return Ok(());
    }
    match std::fs::read(from) {
        Ok(contents) => fastframe_file::write(to, contents),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(error),
    }
}

/// Our own note beside a plain download, `Sirensong-windows-x64.exe`: keep
/// the settings in the per-user folders. The updater's portable marker
/// beside it is what lets the download update itself in place.
pub const PLAIN_FILE: &str = "sirensong-plain.txt";
const PLAIN_TEXT: &str = "sirensong-plain-v1";
/// fastframe-update's marker: a portable copy, which updates itself.
const PORTABLE_FILE: &str = "sirensong-portable.txt";
const PORTABLE_TEXT: &str = "sirensong-portable-v1";
/// What stands beside a copy that is not a plain download: the zip's
/// portable marker and data folder, or an installer's marker and uninstaller.
const NOT_PLAIN: &[&str] = &[
    PORTABLE_FILE,
    "sirensong-data",
    "sirensong-installer.txt",
    "unins000.exe",
];

/// The folder the running executable is in.
pub fn executable_folder() -> Option<PathBuf> {
    std::env::current_exe().ok()?.parent().map(Path::to_path_buf)
}

/// Whether the running copy is a plain download: our note beside it.
fn is_plain_download() -> bool {
    cfg!(windows) && executable_folder().is_some_and(|folder| plain(&folder))
}

fn plain(folder: &Path) -> bool {
    fastframe_dirs::marker(folder, "sirensong", "plain", |file| {
        std::fs::read_to_string(file).ok()
    })
}

/// What a start found beside a plain download.
#[derive(Debug, PartialEq, Eq)]
enum Plain {
    /// Our note was there already.
    Known,
    /// Both notes were written just now.
    Marked,
    /// A zip's portable copy, an installed one, or a copy kept by hand.
    Other,
    /// Nothing could be written there: the copy uses the per-user folders
    /// and can't update itself, as before.
    Unwritable(String),
}

/// On a release build for Windows, a copy started with nothing beside it
/// writes the two notes that make it a plain download: one that updates
/// itself and keeps its settings with an installed copy's.
fn mark_plain_download() -> Option<(log::Level, String)> {
    if !cfg!(windows) || cfg!(debug_assertions) || cfg!(feature = "demo") {
        return None;
    }
    let folder = executable_folder()?;
    match mark_plain(&folder) {
        Plain::Known | Plain::Other => None,
        Plain::Marked => Some((
            log::Level::Info,
            format!(
                "plain download: updates itself in {}, keeps its files in the per-user folders",
                folder.display()
            ),
        )),
        Plain::Unwritable(error) => Some((
            log::Level::Warn,
            format!(
                "plain download, but {} can't be written ({error}); it can't update itself there",
                folder.display()
            ),
        )),
    }
}

/// Writes our note before the portable marker: a start that stops between
/// the two leaves a note alone, which keeps the settings where they were,
/// never a marker alone, which would move them beside the executable.
fn mark_plain(folder: &Path) -> Plain {
    if plain(folder) {
        return Plain::Known;
    }
    let taken = |name: &&str| std::fs::symlink_metadata(folder.join(name)).is_ok();
    if NOT_PLAIN.iter().any(taken) || taken(&PLAIN_FILE) {
        return Plain::Other;
    }
    let note = folder.join(PLAIN_FILE);
    if let Err(error) = std::fs::write(&note, format!("{PLAIN_TEXT}\n")) {
        return Plain::Unwritable(error.to_string());
    }
    if let Err(error) = std::fs::write(folder.join(PORTABLE_FILE), format!("{PORTABLE_TEXT}\n")) {
        let _ = std::fs::remove_file(&note);
        return Plain::Unwritable(error.to_string());
    }
    Plain::Marked
}

/// The log line for the folders a copy uses, `dirs`, chosen for `mode`. An
/// installed copy says nothing.
fn describe(dirs: &AppDirs, mode: &fastframe_dirs::Mode) -> Option<(log::Level, String)> {
    Some(match mode {
        fastframe_dirs::Mode::Installed => return None,
        fastframe_dirs::Mode::Portable {
            folder,
            copied_from: None,
        } => (
            log::Level::Info,
            format!("portable copy: keeping files in {}", folder.display()),
        ),
        fastframe_dirs::Mode::Portable {
            folder,
            copied_from: Some(from),
        } => (
            log::Level::Info,
            format!(
                "portable copy: keeping files in {}, starting from a copy of the settings in {} and the state in {}",
                folder.display(),
                from.config.display(),
                from.state.display()
            ),
        ),
        fastframe_dirs::Mode::Fallback { folder, error } => (
            log::Level::Warn,
            format!(
                "portable copy, but {} is not usable ({error}); keeping files in {} and {}",
                folder.display(),
                dirs.config.display(),
                dirs.state.display()
            ),
        ),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("spotifast-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn portable_marker(folder: &Path) -> bool {
        fastframe_dirs::marker(folder, "sirensong", "portable", |file| {
            std::fs::read_to_string(file).ok()
        })
    }

    /// A plain download started with nothing beside it writes our note and
    /// the updater's marker, which fastframe reads as an updatable portable
    /// copy; from then on it is known as plain, and keeps its settings in
    /// the per-user folders.
    #[test]
    fn a_plain_download_marks_its_folder_once() {
        let downloads = folder("plain-download");
        std::fs::write(downloads.join("Sirensong-windows-x64.exe"), b"").unwrap();
        assert_eq!(mark_plain(&downloads), Plain::Marked);
        assert!(plain(&downloads));
        assert!(portable_marker(&downloads));
        assert!(!downloads.join("sirensong-data").exists());
        assert_eq!(mark_plain(&downloads), Plain::Known);
        let _ = std::fs::remove_dir_all(downloads);
    }

    /// The zip's portable copy, a copy an installer put in place, and a
    /// note left alone by an interrupted start are left as they are: the
    /// zip keeps its files beside it, an installer updates its own way.
    #[test]
    fn only_a_folder_with_nothing_beside_it_becomes_a_plain_download() {
        let zip = folder("plain-zip");
        std::fs::write(zip.join(PORTABLE_FILE), "sirensong-portable-v1\r\n").unwrap();
        assert_eq!(mark_plain(&zip), Plain::Other);
        assert!(!zip.join(PLAIN_FILE).exists());

        let used = folder("plain-zip-data");
        std::fs::create_dir(used.join("sirensong-data")).unwrap();
        assert_eq!(mark_plain(&used), Plain::Other);

        let installed = folder("plain-installed");
        std::fs::write(installed.join("unins000.exe"), b"").unwrap();
        assert_eq!(mark_plain(&installed), Plain::Other);
        assert!(!portable_marker(&installed));

        let interrupted = folder("plain-note-only");
        std::fs::write(interrupted.join(PLAIN_FILE), "something else").unwrap();
        assert_eq!(mark_plain(&interrupted), Plain::Other);
        assert!(!portable_marker(&interrupted));

        for dir in [zip, used, installed, interrupted] {
            let _ = std::fs::remove_dir_all(dir);
        }
    }

    /// A folder that can't be written gets nothing, so the copy runs as
    /// before and Settings says why it can't update itself there.
    #[test]
    fn an_unwritable_folder_gets_no_notes() {
        let base = folder("plain-unwritable");
        let file = base.join("a file");
        std::fs::write(&file, b"").unwrap();
        let inside = file.join("folder");
        assert!(matches!(mark_plain(&inside), Plain::Unwritable(_)));
        assert!(!plain(&inside));
        assert!(!portable_marker(&inside));
        let _ = std::fs::remove_dir_all(base);
    }

    /// #1233: a username Windows refuses as a folder name gets a name it
    /// accepts, and ordinary ids keep the names their caches already have.
    #[test]
    fn playlist_cache_files_have_names_every_system_accepts() {
        let dirs = AppDirs::from(fastframe_dirs::Dirs::inside(Path::new("/data")));
        let playlists = dirs.playlist_cache_dir();
        assert_eq!(
            dirs.playlist_cache_file("alice", "37i9dQZF1E8LT4nAANitx8"),
            playlists.join("alice").join("37i9dQZF1E8LT4nAANitx8.json")
        );
        assert_eq!(
            dirs.playlist_cache_file("|-|shadow|-|", "37i9dQZF1E8LT4nAANitx8"),
            playlists
                .join("~7c2d7c736861646f777c2d7c")
                .join("37i9dQZF1E8LT4nAANitx8.json")
        );
        for id in ["..", ".", "", "a/b", "a\\b", "con:"] {
            let name = path_component(id);
            assert!(name.starts_with('~'), "{id:?} kept as {name:?}");
        }
    }

    /// #1144: a portable copy remembers its window in its own folder.
    #[test]
    fn a_portable_copy_keeps_its_window_file_in_its_folder() {
        let dirs = AppDirs::from(fastframe_dirs::Dirs::inside(Path::new(
            "/usb/spotifast-data",
        )));
        let portable = Found {
            dirs: dirs.clone(),
            portable: true,
            lines: Vec::new(),
        };
        assert_eq!(
            portable.window_file(),
            Some(PathBuf::from("/usb/spotifast-data/state/app.ron"))
        );
        assert_eq!(Found::given(dirs).window_file(), installed_window_file());
    }

    /// #1144: the first run after the file moved opens the window as it was
    /// left, the per-user file stays for an installed copy, and later runs
    /// keep what the portable copy saved.
    #[test]
    fn a_portable_copy_starts_from_a_copy_of_the_window_file() {
        let dir = folder("window-file");
        let from = dir.join("roaming").join("app.ron");
        let to = dir.join("spotifast-data").join("state").join("app.ron");

        adopt_window_file(&from, &to).unwrap();
        assert!(!to.exists(), "nothing to copy");

        std::fs::create_dir_all(from.parent().unwrap()).unwrap();
        std::fs::write(&from, "installed").unwrap();
        adopt_window_file(&from, &to).unwrap();
        assert_eq!(std::fs::read_to_string(&to).unwrap(), "installed");
        assert!(from.exists(), "copied, never moved");

        std::fs::write(&to, "portable").unwrap();
        adopt_window_file(&from, &to).unwrap();
        assert_eq!(std::fs::read_to_string(&to).unwrap(), "portable");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// The first start as Sirensong copies Spotifast's settings and state,
    /// with the sign-in's profile recorded so its grants stay reachable,
    /// leaves behind the old copy's lock and logs, moves the cache, gives
    /// the Connect device Sirensong's default name in place of Spotifast's,
    /// finishes what an earlier attempt left half done, and never runs
    /// again once it has finished.
    #[test]
    fn the_first_start_as_sirensong_brings_over_spotifasts_folders() {
        let root =
            std::env::temp_dir().join(format!("sirensong-migration-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let folders = |name: &str| AppDirs {
            config: root.join(name).join("config"),
            state: root.join(name).join("data"),
            cache: root.join(name).join("cache"),
        };
        let (old, new) = (folders("spotifast"), folders("sirensong"));
        for (path, text) in [
            // Omarchy's hook, run before the first start.
            (new.config.join("themes").join("omarchy.json"), "{}"),
            (
                old.config.join("settings.json"),
                "{\"device_name\":\"Spotifast\",\"volume\":37}",
            ),
            (old.config.join("themes").join("mine.json"), "{}"),
            (old.state.join("history.json"), "[]"),
            (old.state.join("instance"), "lock"),
            (old.state.join("spotifast.log"), "log"),
            (old.cache.join("art").join("cover"), "jpeg"),
            // The new copy's own lock, made before its folders are found.
            (new.state.join("instance"), "lock"),
            // Left by an attempt that stopped part way, and a start since.
            (new.state.join(MIGRATING), ""),
            (new.config.join("settings.json"), "{}"),
            (new.state.join("history.json"), "[\"stale\"]"),
        ] {
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        }
        let profile = format!(
            "{:x}",
            <sha2::Sha256 as sha2::Digest>::digest(old.state.to_string_lossy().as_bytes())
        );

        let lines = migrate_folders(&old, &new);
        assert_eq!(lines.len(), 3, "{lines:?}");
        let settings: serde_json::Value = serde_json::from_str(
            &std::fs::read_to_string(new.config.join("settings.json")).unwrap(),
        )
        .unwrap();
        assert_eq!(settings["device_name"], "Sirensong");
        assert_eq!(settings["volume"], 37);
        assert!(new.config.join("themes").join("mine.json").is_file());
        assert_eq!(
            std::fs::read_to_string(new.state.join("history.json")).unwrap(),
            "[]",
            "what a half-done attempt left is replaced"
        );
        assert_eq!(
            std::fs::read_to_string(new.state.join("credential-profile")).unwrap(),
            profile,
            "the sign-in follows the copy"
        );
        assert_eq!(
            std::fs::read_to_string(new.state.join("instance")).unwrap(),
            "lock"
        );
        assert!(!new.state.join("spotifast.log").exists());
        assert!(new.cache.join("art").join("cover").is_file(), "moved");
        assert!(!old.cache.exists());
        assert!(
            old.config.join("settings.json").is_file(),
            "the old copy keeps working"
        );
        assert!(!root.join("sirensong").join("data.partial").exists());
        assert!(!root.join("sirensong").join("config.partial").exists());
        assert!(!new.state.join(MIGRATING).exists());

        std::fs::write(new.config.join("settings.json"), "{\"changed\":1}").unwrap();
        assert!(migrate_folders(&old, &new).is_empty(), "only once");
        assert_eq!(
            std::fs::read_to_string(new.config.join("settings.json")).unwrap(),
            "{\"changed\":1}"
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    /// Sirensong's own folders are never replaced: a first start with no
    /// Spotifast notes that, and Spotifast's folders appearing later, or
    /// found beside Sirensong's own data, bring nothing over.
    #[test]
    fn sirensongs_own_folders_are_never_replaced() {
        let root = std::env::temp_dir().join(format!(
            "sirensong-migration-own-test-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&root);
        let folders = |name: &str| AppDirs {
            config: root.join(name).join("config"),
            state: root.join(name).join("data"),
            cache: root.join(name).join("cache"),
        };
        let (old, new) = (folders("spotifast"), folders("sirensong"));
        assert!(migrate_folders(&old, &new).is_empty());
        assert!(new.state.join(MIGRATED).is_file(), "nothing to bring over");
        std::fs::create_dir_all(&old.config).unwrap();
        std::fs::write(old.config.join("settings.json"), "{\"old\":1}").unwrap();
        std::fs::create_dir_all(&new.config).unwrap();
        std::fs::write(new.config.join("settings.json"), "{\"mine\":1}").unwrap();
        assert!(migrate_folders(&old, &new).is_empty(), "appeared later");

        std::fs::remove_file(new.state.join(MIGRATED)).unwrap();
        assert!(
            migrate_folders(&old, &new).is_empty(),
            "beside its own data"
        );
        assert!(new.state.join(MIGRATED).is_file());
        assert_eq!(
            std::fs::read_to_string(new.config.join("settings.json")).unwrap(),
            "{\"mine\":1}"
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    /// macOS keeps settings and state in one folder: it is brought over
    /// once, without a warning, and a name of your own stays.
    #[test]
    fn one_folder_for_settings_and_state_is_brought_over_once() {
        let root = std::env::temp_dir().join(format!(
            "sirensong-migration-shared-test-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&root);
        let folders = |name: &str| AppDirs {
            config: root.join(name).join("support"),
            state: root.join(name).join("support"),
            cache: root.join(name).join("cache"),
        };
        let (old, new) = (folders("spotifast"), folders("sirensong"));
        std::fs::create_dir_all(&old.config).unwrap();
        let mine = "{\"device_name\":\"Device Spotifast\"}";
        std::fs::write(old.config.join("settings.json"), mine).unwrap();
        let lines = migrate_folders(&old, &new);
        assert!(
            lines.iter().all(|(level, _)| *level == log::Level::Info),
            "{lines:?}"
        );
        assert_eq!(lines.len(), 1, "{lines:?}");
        assert_eq!(
            std::fs::read_to_string(new.config.join("settings.json")).unwrap(),
            mine
        );
        assert!(new.state.join(MIGRATED).is_file());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn the_log_says_which_folders_a_portable_copy_uses_and_why() {
        let installed = AppDirs::from(fastframe_dirs::Dirs::inside(Path::new("/user")));
        assert!(describe(&installed, &fastframe_dirs::Mode::Installed).is_none());
        let folder = PathBuf::from("/usb/Spotifast/spotifast-data");
        let portable = AppDirs::from(fastframe_dirs::Dirs::inside(&folder));
        let (level, line) = describe(
            &portable,
            &fastframe_dirs::Mode::Portable {
                folder: folder.clone(),
                copied_from: Some(fastframe_dirs::Dirs::inside(Path::new("/user"))),
            },
        )
        .unwrap();
        assert_eq!(level, log::Level::Info);
        assert!(
            line.contains("spotifast-data") && line.contains("/user"),
            "{line}"
        );
        let (level, line) = describe(
            &installed,
            &fastframe_dirs::Mode::Fallback {
                folder,
                error: std::io::Error::from(std::io::ErrorKind::PermissionDenied),
            },
        )
        .unwrap();
        assert_eq!(level, log::Level::Warn);
        assert!(
            line.contains("not usable") && line.contains("/user"),
            "{line}"
        );
    }

    /// Installed copies, and every copy on Linux and macOS, keep the folders
    /// they always had.
    #[test]
    fn the_per_user_folders_are_sirensongs() {
        let Some(project) = directories::ProjectDirs::from("me", "paolino", "sirensong") else {
            return;
        };
        let dirs = AppDirs::installed();
        assert_eq!(dirs.config, project.config_dir());
        assert_eq!(
            dirs.state,
            project.state_dir().unwrap_or(project.data_local_dir())
        );
        assert_eq!(dirs.cache, project.cache_dir());
    }
}
