//! How long what came from Spotify is kept on this computer unused: the
//! artwork, the lyrics and the playlists' songs. What would go is counted and
//! shown first, and nothing is deleted until the listener says so once.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::time::{Duration, Instant, SystemTime};

use crate::paths::AppDirs;
use crate::settings::KeepLevel;

const DAY: Duration = Duration::from_secs(24 * 60 * 60);

/// Notes that `path` was used, for its expiry: on the file itself, once a day
/// at most, so reading a cover writes nothing most of the time.
pub fn used(path: &Path) {
    let recent = std::fs::metadata(path)
        .and_then(|metadata| metadata.modified())
        .is_ok_and(|at| at.elapsed().is_ok_and(|age| age < DAY));
    if recent {
        return;
    }
    let touched = std::fs::OpenOptions::new()
        .write(true)
        .open(path)
        .and_then(|file| file.set_modified(SystemTime::now()));
    if let Err(error) = touched
        && error.kind() != std::io::ErrorKind::NotFound
    {
        log::debug!("couldn't note that a kept file was used: {error}");
    }
}

/// One thing that has gone unused: a cover, a song's lyrics, or a playlist's
/// copy, which is several files.
#[derive(Clone, Debug, PartialEq)]
struct Copy {
    files: Vec<PathBuf>,
    bytes: u64,
    /// Where a playlist's copy is locked while it changes.
    playlist: bool,
}

/// What is kept, and what of it has gone unused for long enough to go.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Kept {
    /// The playlists, Liked Songs, Library, Home and lyrics kept.
    pub saved: u64,
    pub unused: usize,
    pub unused_bytes: u64,
}

/// The plain files directly in `dir` with their sizes and when they were
/// last written or used; none of a folder that is missing or a link.
fn files(dir: &Path) -> Vec<(PathBuf, u64, SystemTime)> {
    let plain = std::fs::symlink_metadata(dir).is_ok_and(|metadata| metadata.is_dir());
    if !plain {
        return Vec::new();
    }
    std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|entry| {
            let metadata = std::fs::symlink_metadata(entry.path()).ok()?;
            metadata
                .is_file()
                .then(|| Some((entry.path(), metadata.len(), metadata.modified().ok()?)))?
        })
        .collect()
}

/// The playlist a file in an account's folder belongs to; none for what is
/// no part of a playlist's copy.
fn playlist_of(path: &Path) -> Option<&str> {
    let name = path.file_name()?.to_str()?;
    let (id, rest) = name.split_once('.')?;
    let part = rest == "json" || rest == "manifest.json" || rest.starts_with("rows.");
    (part && !id.is_empty()).then_some(id)
}

/// What has gone unused for `limit` at `now`, counted from `since` at the
/// earliest: when this was first run here, so nothing is judged by a date it
/// never had.
fn unused(dirs: &AppDirs, limit: Duration, since: SystemTime, now: SystemTime) -> Vec<Copy> {
    let old = |at: SystemTime| {
        now.duration_since(at.max(since))
            .is_ok_and(|age| age > limit)
    };
    let mut copies = Vec::new();
    // Waveforms are not judged by age: a song heard months ago shows its
    // shape again. They go only when cleared, or past their own limit.
    for dir in [dirs.art_cache_dir(), dirs.lyrics_cache_dir()] {
        for (path, bytes, at) in files(&dir) {
            if old(at) {
                copies.push(Copy {
                    files: vec![path],
                    bytes,
                    playlist: false,
                });
            }
        }
    }
    let accounts = std::fs::read_dir(dirs.playlist_cache_dir())
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path());
    for account in accounts {
        let mut playlists: HashMap<String, (Copy, SystemTime)> = HashMap::new();
        for (path, bytes, at) in files(&account) {
            let Some(id) = playlist_of(&path) else {
                continue;
            };
            let (copy, newest) = playlists.entry(id.to_string()).or_insert_with(|| {
                (
                    Copy {
                        files: Vec::new(),
                        bytes: 0,
                        playlist: true,
                    },
                    SystemTime::UNIX_EPOCH,
                )
            });
            copy.files.push(path);
            copy.bytes += bytes;
            *newest = (*newest).max(at);
        }
        copies.extend(
            playlists
                .into_values()
                .filter(|(_, newest)| old(*newest))
                .map(|(copy, _)| copy),
        );
    }
    copies
}

fn measure(dirs: &AppDirs, level: KeepLevel, since: SystemTime) -> Kept {
    let mut saved = 0;
    for dir in dirs
        .account_snapshot_dirs()
        .into_iter()
        .chain([dirs.lyrics_cache_dir()])
    {
        saved += files(&dir).iter().map(|(_, bytes, _)| bytes).sum::<u64>();
    }
    for account in std::fs::read_dir(dirs.playlist_cache_dir())
        .into_iter()
        .flatten()
        .flatten()
    {
        saved += files(&account.path())
            .iter()
            .map(|(_, bytes, _)| bytes)
            .sum::<u64>();
    }
    let copies = level
        .unused_for()
        .map(|limit| unused(dirs, limit, since, SystemTime::now()))
        .unwrap_or_default();
    Kept {
        saved,
        unused: copies.len(),
        unused_bytes: copies.iter().map(|copy| copy.bytes).sum(),
    }
}

/// Deletes what has gone unused, and nothing under a level that keeps it for
/// good. A playlist's copy goes under its account's lock, and only if it is
/// still unused then.
fn delete(dirs: &AppDirs, level: KeepLevel, since: SystemTime, now: SystemTime) {
    let Some(limit) = level.unused_for() else {
        return;
    };
    let copies = unused(dirs, limit, since, now);
    let (mut gone, mut bytes) = (0_usize, 0_u64);
    for copy in &copies {
        let Some(first) = copy.files.first() else {
            continue;
        };
        let lock = if copy.playlist {
            match crate::backend::playlist_cache_lock(first) {
                Ok(lock) => Some(lock),
                Err(error) => {
                    log::warn!("couldn't lock a playlist's copy to delete it: {error}");
                    continue;
                }
            }
        } else {
            None
        };
        let used_since = copy.files.iter().any(|file| {
            std::fs::metadata(file)
                .and_then(|metadata| metadata.modified())
                .is_ok_and(|at| {
                    now.duration_since(at.max(since))
                        .is_ok_and(|age| age <= limit)
                })
        });
        if used_since {
            continue;
        }
        for file in &copy.files {
            if let Err(error) = std::fs::remove_file(file)
                && error.kind() != std::io::ErrorKind::NotFound
            {
                log::warn!("couldn't delete an unused copy: {error}");
            }
        }
        drop(lock);
        gone += 1;
        bytes += copy.bytes;
    }
    if gone > 0 {
        log::info!("deleted {gone} unused copies, {bytes} bytes");
    }
}

/// How often what is kept is measured while Settings shows it.
const REFRESH_AFTER: Duration = Duration::from_secs(10);
/// How long after a start the unused copies go, once that was agreed to.
const DELETE_AFTER: Duration = Duration::from_secs(120);

/// What is kept, measured off the UI thread while Settings shows it, and what
/// is deleted there.
pub struct Watch {
    pub kept: Option<Kept>,
    pending: Option<Receiver<Kept>>,
    checked: Option<Instant>,
    started: Instant,
    deleted_at_start: bool,
}

impl Default for Watch {
    fn default() -> Self {
        Self {
            kept: None,
            pending: None,
            checked: None,
            started: Instant::now(),
            deleted_at_start: false,
        }
    }
}

impl Watch {
    /// Measure again, as after a level was chosen or something cleared.
    pub fn invalidate(&mut self) {
        self.pending = None;
        self.checked = None;
    }

    fn work(
        &mut self,
        dirs: &AppDirs,
        level: KeepLevel,
        since: i64,
        deleting: bool,
        ctx: &egui::Context,
    ) {
        let (dirs, ctx) = (dirs.clone(), ctx.clone());
        let since =
            SystemTime::UNIX_EPOCH + Duration::from_secs(u64::try_from(since).unwrap_or(0));
        let (send, receive) = mpsc::channel();
        let spawned = std::thread::Builder::new()
            .name("kept-copies".into())
            .spawn(move || {
                if deleting {
                    delete(&dirs, level, since, SystemTime::now());
                }
                let _ = send.send(measure(&dirs, level, since));
                ctx.request_repaint();
            });
        match spawned {
            Ok(_) => self.pending = Some(receive),
            Err(error) => log::warn!("could not start measuring what is kept: {error}"),
        }
        self.checked = Some(Instant::now());
    }

    /// Called while Settings draws its Storage section.
    pub fn update(&mut self, dirs: &AppDirs, level: KeepLevel, since: i64, ctx: &egui::Context) {
        if let Some(pending) = &self.pending {
            match pending.try_recv() {
                Ok(kept) => {
                    self.kept = Some(kept);
                    self.pending = None;
                }
                Err(TryRecvError::Disconnected) => self.pending = None,
                Err(TryRecvError::Empty) => return,
            }
        }
        if self
            .checked
            .is_none_or(|checked| checked.elapsed() >= REFRESH_AFTER)
        {
            self.work(dirs, level, since, false, ctx);
        }
        ctx.request_repaint_after(REFRESH_AFTER);
    }

    /// Deletes the unused copies now, as the listener asked.
    pub fn delete_now(
        &mut self,
        dirs: &AppDirs,
        level: KeepLevel,
        since: i64,
        ctx: &egui::Context,
    ) {
        self.work(dirs, level, since, true, ctx);
    }

    /// Once in a while after a start, deletes them by itself: only once the
    /// listener agreed to it.
    pub fn delete_when_due(
        &mut self,
        dirs: &AppDirs,
        level: KeepLevel,
        since: i64,
        agreed: bool,
        ctx: &egui::Context,
    ) {
        if agreed && !self.deleted_at_start && self.started.elapsed() >= DELETE_AFTER {
            self.deleted_at_start = true;
            self.work(dirs, level, since, true, ctx);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dirs(name: &str) -> AppDirs {
        let root =
            std::env::temp_dir().join(format!("sirensong-keep-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        AppDirs {
            config: root.join("config"),
            state: root.join("state"),
            cache: root.join("cache"),
        }
    }

    fn put(path: &Path, bytes: usize, days_ago: u64, now: SystemTime) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, vec![0; bytes]).unwrap();
        std::fs::OpenOptions::new()
            .write(true)
            .open(path)
            .unwrap()
            .set_modified(now - DAY * days_ago as u32)
            .unwrap();
    }

    /// Standard lets go of what went unused for 60 days, More for 180, and
    /// Everything of nothing; a playlist's copy is as recent as its newest
    /// file and goes whole; what is no copy stays.
    #[test]
    fn unused_copies_go_by_level_and_nothing_else_does() {
        let dirs = dirs("levels");
        let now = SystemTime::now();
        let long_ago = now - DAY * 1000;
        let art = dirs.art_cache_dir();
        put(&art.join("new"), 10, 59, now);
        put(&art.join("old"), 100, 61, now);
        put(&art.join("older"), 1000, 181, now);
        put(&dirs.lyrics_cache_dir().join("words.json"), 7, 61, now);
        let account = dirs.account_playlist_cache_dir("someone");
        put(&account.join("stale.manifest.json"), 1, 90, now);
        put(&account.join("stale.rows.18e03ed12b21a564"), 20, 100, now);
        put(&account.join("live.manifest.json"), 1, 5, now);
        put(&account.join("live.rows.18e03ed12b21a565"), 20, 300, now);
        put(&account.join(".playlist-cache.lock"), 0, 400, now);
        put(&account.join("unknown.txt"), 3, 400, now);
        put(&dirs.history_file(), 9, 400, now);
        let sum = |level: KeepLevel| {
            let copies = level
                .unused_for()
                .map(|limit| unused(&dirs, limit, long_ago, now))
                .unwrap_or_default();
            (
                copies.len(),
                copies.iter().map(|copy| copy.bytes).sum::<u64>(),
            )
        };
        assert_eq!(sum(KeepLevel::Standard), (4, 100 + 1000 + 7 + 21));
        assert_eq!(sum(KeepLevel::More), (1, 1000));
        assert_eq!(sum(KeepLevel::Everything), (0, 0));

        delete(&dirs, KeepLevel::Everything, long_ago, now);
        assert!(art.join("older").exists(), "kept for good");
        delete(&dirs, KeepLevel::Standard, long_ago, now);
        for left in [
            art.join("new"),
            account.join("live.manifest.json"),
            account.join("live.rows.18e03ed12b21a565"),
            account.join(".playlist-cache.lock"),
            account.join("unknown.txt"),
            dirs.history_file(),
        ] {
            assert!(left.exists(), "{}", left.display());
        }
        for gone in [
            art.join("old"),
            art.join("older"),
            dirs.lyrics_cache_dir().join("words.json"),
            account.join("stale.manifest.json"),
            account.join("stale.rows.18e03ed12b21a564"),
        ] {
            assert!(!gone.exists(), "{}", gone.display());
        }
        let _ = std::fs::remove_dir_all(dirs.cache.parent().unwrap());
    }

    /// Nothing is older than the day this first ran here, whatever its date.
    #[test]
    fn the_first_run_starts_the_count() {
        let dirs = dirs("since");
        let now = SystemTime::now();
        put(&dirs.art_cache_dir().join("cover"), 10, 500, now);
        let limit = KeepLevel::Standard.unused_for().unwrap();
        assert!(unused(&dirs, limit, now - DAY * 59, now).is_empty());
        assert_eq!(unused(&dirs, limit, now - DAY * 61, now).len(), 1);
        let _ = std::fs::remove_dir_all(dirs.cache.parent().unwrap());
    }

    /// Using a copy keeps it, and a copy used a moment ago is not written to.
    #[test]
    fn a_used_copy_is_kept() {
        let dirs = dirs("used");
        let now = SystemTime::now();
        let cover = dirs.art_cache_dir().join("cover");
        put(&cover, 10, 200, now);
        let at = || std::fs::metadata(&cover).unwrap().modified().unwrap();
        used(&cover);
        assert!(at() > now - DAY, "noted");
        let noted = now - DAY / 2;
        std::fs::OpenOptions::new()
            .write(true)
            .open(&cover)
            .unwrap()
            .set_modified(noted)
            .unwrap();
        let before = at();
        used(&cover);
        assert_eq!(at(), before, "once a day");
        assert_eq!(std::fs::read(&cover).unwrap(), [0; 10], "as it was");
        used(&dirs.art_cache_dir().join("missing"));
        assert!(!dirs.art_cache_dir().join("missing").exists());
        let _ = std::fs::remove_dir_all(dirs.cache.parent().unwrap());
    }

    /// At a start, they go by themselves only once that was agreed to, and
    /// not before Sirensong has settled.
    #[test]
    fn nothing_goes_by_itself_until_agreed() {
        let dirs = dirs("agreed");
        let now = SystemTime::now();
        let cover = dirs.art_cache_dir().join("cover");
        put(&cover, 10, 500, now);
        let ctx = egui::Context::default();
        let due = || Watch {
            started: Instant::now()
                .checked_sub(DELETE_AFTER * 2)
                .expect("the computer has run that long"),
            ..Watch::default()
        };
        let finish = |watch: &Watch| {
            if let Some(pending) = &watch.pending {
                let _ = pending.recv();
            }
        };
        let mut watch = due();
        watch.delete_when_due(&dirs, KeepLevel::Standard, 0, false, &ctx);
        finish(&watch);
        assert!(cover.exists(), "not agreed to");
        let mut watch = Watch::default();
        watch.delete_when_due(&dirs, KeepLevel::Standard, 0, true, &ctx);
        finish(&watch);
        assert!(cover.exists(), "just started");
        let mut watch = due();
        watch.delete_when_due(&dirs, KeepLevel::Standard, 0, true, &ctx);
        finish(&watch);
        assert!(!cover.exists());
        let _ = std::fs::remove_dir_all(dirs.cache.parent().unwrap());
    }
}
