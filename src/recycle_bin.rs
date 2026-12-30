//! Sirensong's recycling bin: a copy of each playlist deleted or taken out
//! of the library, kept on this computer so it can be put back.
//!
//! Each account has a bin folder of its own, and each playlist in it is two
//! files: `<key>.json` with what is needed to put it back, and `<key>.jpg`
//! with its cover when there was one. The key, the file name, is the
//! copy's identity: the playlist's id and when it went in, so a playlist
//! deleted twice has two copies and neither overwrites the other. The
//! cover is written first, so a finished `.json` always has its cover.

use std::future::Future;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use serde::{Deserialize, Serialize};

use crate::api::ApiError;
use crate::api::client::PLAYLIST_WRITE_LIMIT;
use crate::api::models::{Playlist, PlaylistItem};
use crate::backend::{ApiRequest, ApiResponse};
use crate::folders::{Place, Row};
use crate::player::RootlistEntry;

/// How long a copy stays when the bin does not keep them forever.
pub const KEEP_DAYS: i64 = 90;
const DAY: i64 = 24 * 60 * 60;
/// A file in the bin that can't be read goes only once it is this old, so
/// one being written now is never taken for one.
const BROKEN_AGE: std::time::Duration = std::time::Duration::from_secs(DAY as u64);
/// A cover without its copy goes only once it is this old: the cover is
/// written just before its copy.
const LONE_COVER_AGE: std::time::Duration = std::time::Duration::from_secs(60 * 60);

/// One playlist in the bin, as kept on disk.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Entry {
    pub id: String,
    /// The account whose library it was in. Only that account sees it.
    pub account: String,
    pub uri: String,
    pub name: String,
    /// As Spotify gave it, which may hold links.
    pub description: String,
    pub owner_id: Option<String>,
    pub owned: bool,
    pub public: Option<bool>,
    pub collaborative: bool,
    /// The songs in their order.
    pub songs: Vec<Song>,
    pub total: u32,
    pub place: Spot,
    /// The playlist's own color, `#RRGGBB`.
    pub colour: Option<String>,
    /// When it went into the bin, in seconds since 1970.
    pub deleted_at: i64,
    pub cover_url: Option<String>,
    /// Whether `<key>.jpg` holds its cover.
    pub cover: bool,
    /// The new playlist it is being made again as, written as soon as
    /// Spotify made it, so a second try goes on with that one.
    pub remade_as: Option<Playlist>,
    /// How many of its songs (files on a computer aside) are in the new
    /// playlist, in order from the first.
    pub songs_added: usize,
    /// Whether the new playlist has its cover.
    pub cover_done: bool,
}

/// One song of a kept playlist.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Song {
    pub uri: String,
    pub added_at: Option<String>,
    pub is_local: bool,
}

impl Song {
    fn from_row(row: &PlaylistItem) -> Option<Self> {
        let uri = row.playable()?.uri();
        (!uri.is_empty()).then(|| Self {
            uri: uri.to_string(),
            added_at: row.added_at.clone(),
            is_local: row.is_local || uri.starts_with("spotify:local:"),
        })
    }
}

/// Where a playlist sat in the library's folders.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Spot {
    /// The folder it was directly inside, by id.
    pub folder: Option<String>,
    pub folder_name: Option<String>,
    /// The playlist just above it in that folder, by URI.
    pub previous: Option<String>,
}

/// A playlist in the bin as the settings page lists it.
#[derive(Clone, Debug, PartialEq)]
pub struct Shown {
    /// The copy's key: its file name in the bin.
    pub key: String,
    /// The playlist's id.
    pub id: String,
    pub name: String,
    pub songs: usize,
    /// How many of its songs are files on a computer.
    pub local: usize,
    pub deleted_at: i64,
    /// Where it was, to go back there.
    pub place: Spot,
    pub colour: Option<String>,
    /// The kept cover, as an image URI and its bytes.
    pub cover: Option<(String, Arc<[u8]>)>,
}

/// Whether a copy made at `deleted_at` is older than the bin keeps.
pub fn expired(deleted_at: i64, now: i64) -> bool {
    now.saturating_sub(deleted_at) > KEEP_DAYS * DAY
}

/// The key of a copy of playlist `id` kept at `at`, a time in milliseconds.
pub fn key_for(id: &str, at: i64) -> String {
    format!("{}-{at}", crate::paths::path_component(id))
}

/// Whether `key` can name a copy: one file name in the bin folder and
/// nothing else.
pub fn valid_key(key: &str) -> bool {
    !key.is_empty()
        && !key.starts_with('.')
        && key
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b'-' | b'~'))
}

fn checked(key: &str) -> std::io::Result<&str> {
    if valid_key(key) {
        Ok(key)
    } else {
        Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "not a recycling bin key",
        ))
    }
}

fn json_file(dir: &Path, key: &str) -> PathBuf {
    dir.join(format!("{key}.json"))
}

fn cover_file(dir: &Path, key: &str) -> PathBuf {
    dir.join(format!("{key}.jpg"))
}

/// Keeps a new copy, the cover first. A copy already kept under `key` is
/// never overwritten. Off the UI thread.
pub fn keep(dir: &Path, key: &str, entry: &Entry, cover: Option<&[u8]>) -> std::io::Result<()> {
    let key = checked(key)?;
    if json_file(dir, key).exists() {
        return Err(std::io::Error::new(
            std::io::ErrorKind::AlreadyExists,
            "a copy with this key is already in the recycling bin",
        ));
    }
    if let Some(cover) = cover {
        fastframe_file::write(&cover_file(dir, key), cover)?;
    }
    save(dir, key, entry)
}

/// Writes a kept copy again, as a remake goes along.
fn save(dir: &Path, key: &str, entry: &Entry) -> std::io::Result<()> {
    let json = serde_json::to_vec_pretty(entry).map_err(std::io::Error::other)?;
    fastframe_file::write(&json_file(dir, checked(key)?), &json)
}

/// The copy kept under `key`.
pub fn read(dir: &Path, key: &str) -> std::io::Result<Entry> {
    let bytes = std::fs::read(json_file(dir, checked(key)?))?;
    let entry: Entry = serde_json::from_slice(&bytes).map_err(std::io::Error::other)?;
    if entry.id.is_empty() {
        return Err(std::io::Error::other("a recycling bin copy without a playlist"));
    }
    Ok(entry)
}

/// The kept cover of a copy, when it has one.
pub fn read_cover(dir: &Path, key: &str) -> Option<Vec<u8>> {
    std::fs::read(cover_file(dir, checked(key).ok()?)).ok()
}

/// Takes a copy out of the bin for good.
pub fn remove(dir: &Path, key: &str) -> std::io::Result<()> {
    let key = checked(key)?;
    for path in [json_file(dir, key), cover_file(dir, key)] {
        match std::fs::remove_file(path) {
            Err(error) if error.kind() != std::io::ErrorKind::NotFound => return Err(error),
            _ => {}
        }
    }
    Ok(())
}

/// How long ago a file was last written; `None` when that can't be told.
fn age(path: &Path) -> Option<std::time::Duration> {
    std::fs::metadata(path).ok()?.modified().ok()?.elapsed().ok()
}

/// When a file was last written, in seconds since 1970.
fn written_at(path: &Path) -> Option<i64> {
    let modified = std::fs::metadata(path).ok()?.modified().ok()?;
    let since = modified.duration_since(std::time::UNIX_EPOCH).ok()?;
    i64::try_from(since.as_secs()).ok()
}

/// Whether a copy goes when the bin is pruned: older than the bin keeps,
/// and neither being made again as a new playlist nor in `keep`, the
/// copies being put back.
fn prunable(key: &str, entry: &Entry, keep: &[String], now: i64) -> bool {
    expired(entry.deleted_at, now) && entry.remade_as.is_none() && !keep.iter().any(|held| held == key)
}

/// A copy read from `path`, its time the file's when it has none; `None`
/// for a file that can't be opened now, `Some(None)` for one that holds
/// no copy.
fn parse(path: &Path, now: i64) -> Option<Option<Entry>> {
    let bytes = std::fs::read(path).ok()?;
    Some(
        serde_json::from_slice::<Entry>(&bytes)
            .ok()
            .filter(|entry| !entry.id.is_empty())
            .map(|mut entry| {
                if entry.deleted_at <= 0 {
                    entry.deleted_at = written_at(path).unwrap_or(now);
                }
                entry
            }),
    )
}

/// The copies a prune would take, in every account's folder under `root`;
/// with `remove`, they go. Counted on this computer only.
pub fn expired_everywhere(root: &Path, keep: &[String], now: i64, remove_them: bool) -> usize {
    let Ok(folders) = std::fs::read_dir(root) else {
        return 0;
    };
    let mut count = 0;
    for folder in folders.flatten().map(|folder| folder.path()).filter(|path| path.is_dir()) {
        let Ok(files) = std::fs::read_dir(&folder) else {
            continue;
        };
        for path in files.flatten().map(|file| file.path()) {
            if path.extension().and_then(|extension| extension.to_str()) != Some("json") {
                continue;
            }
            let Some(key) = path
                .file_stem()
                .and_then(|stem| stem.to_str())
                .filter(|stem| valid_key(stem))
            else {
                continue;
            };
            if let Some(Some(entry)) = parse(&path, now)
                && prunable(key, &entry, keep, now)
            {
                count += 1;
                if remove_them && let Err(error) = remove(&folder, key) {
                    log::warn!("couldn't empty an old recycling bin entry: {error}");
                }
            }
        }
    }
    count
}

/// `account`'s copies in the bin, newest first. A file that isn't a copy
/// is never listed. With `prune`, copies older than the bin keeps go
/// first (but none being made again as a new playlist, and none in
/// `keep`), and so do a file that isn't a copy, once a day old, and a
/// cover left without its copy, once an hour old (one being written now
/// stays).
pub fn list(dir: &Path, account: &str, prune: bool, keep: &[String], now: i64) -> Vec<Shown> {
    let Ok(files) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut entries = Vec::new();
    let mut covers = Vec::new();
    for file in files.flatten() {
        let path = file.path();
        let Some(key) = path
            .file_stem()
            .and_then(|stem| stem.to_str())
            .filter(|stem| valid_key(stem))
            .map(str::to_string)
        else {
            continue;
        };
        match path.extension().and_then(|extension| extension.to_str()) {
            Some("json") => {
                // A file that can't be opened now may open later; only one
                // read whole that holds no copy is broken.
                let Some(parsed) = parse(&path, now) else {
                    continue;
                };
                let Some(entry) = parsed else {
                    if prune
                        && age(&path).is_some_and(|age| age > BROKEN_AGE)
                        && let Err(error) = remove(dir, &key)
                    {
                        log::warn!("couldn't remove a broken recycling bin file: {error}");
                    }
                    continue;
                };
                if entry.account != account {
                    continue;
                }
                if prune && prunable(&key, &entry, keep, now) {
                    if let Err(error) = remove(dir, &key) {
                        log::warn!("couldn't empty an old recycling bin entry: {error}");
                    }
                    continue;
                }
                entries.push((key, entry));
            }
            Some("jpg") => covers.push(path),
            _ => {}
        }
    }
    for cover in covers.into_iter().filter(|_| prune) {
        if !cover.with_extension("json").exists()
            && age(&cover).is_some_and(|age| age > LONE_COVER_AGE)
        {
            let _ = std::fs::remove_file(cover);
        }
    }
    entries.sort_by(|(a_key, a), (b_key, b)| {
        b.deleted_at
            .cmp(&a.deleted_at)
            .then_with(|| a.name.cmp(&b.name))
            .then_with(|| a_key.cmp(b_key))
    });
    entries
        .into_iter()
        .map(|(key, entry)| {
            let cover = entry
                .cover
                .then(|| read_cover(dir, &key))
                .flatten()
                .map(|bytes| (format!("bytes://recycle-bin/{key}.jpg"), Arc::from(bytes)));
            Shown {
                cover,
                ..Shown::of(&key, &entry)
            }
        })
        .collect()
}

impl Shown {
    /// How a kept copy shows in the bin, before its cover is read.
    pub fn of(key: &str, entry: &Entry) -> Self {
        Self {
            key: key.to_string(),
            id: entry.id.clone(),
            name: entry.name.clone(),
            songs: entry.songs.len(),
            local: entry.songs.iter().filter(|song| song.is_local).count(),
            deleted_at: entry.deleted_at,
            place: entry.place.clone(),
            colour: entry.colour.clone(),
            cover: None,
        }
    }
}

/// Where a playlist sits in a library tree.
pub fn spot_in(tree: &[RootlistEntry], uri: &str) -> Spot {
    let Some(at) = tree
        .iter()
        .position(|row| matches!(row, RootlistEntry::Playlist(held) if held == uri))
    else {
        return Spot::default();
    };
    let folder = crate::folders::parent(tree, &Row::Playlist(uri.to_string()));
    let folder_name = folder.as_ref().and_then(|id| {
        crate::folders::folders(tree)
            .into_iter()
            .find(|folder| folder.id == *id)
            .map(|folder| folder.name)
    });
    // The playlist above it at the same depth, passing over folders.
    let mut depth = 0usize;
    let mut previous = None;
    for row in tree[..at].iter().rev() {
        match row {
            RootlistEntry::FolderEnd => depth += 1,
            RootlistEntry::FolderStart { .. } if depth == 0 => break,
            RootlistEntry::FolderStart { .. } => depth -= 1,
            RootlistEntry::Playlist(held) if depth == 0 => {
                previous = Some(held.clone());
                break;
            }
            RootlistEntry::Playlist(_) => {}
        }
    }
    Spot {
        folder,
        folder_name,
        previous,
    }
}

/// Where a playlist put back goes: after the playlist it followed if that
/// is still there, else at the top of its folder, else at the top of the
/// library. `true` when its folder is gone.
pub fn place_back(tree: &[RootlistEntry], spot: &Spot) -> (Place, bool) {
    if let Some(previous) = &spot.previous
        && tree
            .iter()
            .any(|row| matches!(row, RootlistEntry::Playlist(held) if held == previous))
    {
        return (Place::AfterPlaylist(previous.clone()), false);
    }
    match &spot.folder {
        Some(folder) if crate::folders::folder_span(tree, folder).is_some() => {
            (Place::InFolder(folder.clone()), false)
        }
        Some(_) => (Place::Start, true),
        None => (Place::Start, false),
    }
}

/// How the bin's work reaches Spotify and the cover store.
pub(crate) trait Route: Sync {
    fn call(&self, request: ApiRequest) -> impl Future<Output = ApiResponse> + Send;
    fn cover(&self, url: &str) -> impl Future<Output = Option<Arc<[u8]>>> + Send;
}

/// What a playlist being put in the bin needs besides its copy.
#[derive(Clone, Debug)]
pub struct Recycle {
    /// The new copy's key.
    pub key: String,
    pub entry: Entry,
    /// Its version as Spotify told it this session; `None` when it didn't.
    pub snapshot_id: Option<String>,
    /// Whether the library or a page listed it, so its name and cover are
    /// in the entry already.
    pub listed: bool,
    /// The playlist's own page file, when signed in.
    pub cache: Option<PathBuf>,
}

/// A playlist made again from its copy.
#[derive(Clone, Debug)]
pub struct Recreated {
    pub playlist: Playlist,
    /// The songs that could go in, which are all but files on a computer.
    pub songs: usize,
    /// How many of those are in it now, counting an earlier try.
    pub added: usize,
    pub local: usize,
    pub error: Option<ApiError>,
    /// Its cover was to go back on and didn't; the copy stays for that.
    pub cover_missing: bool,
}

/// Whether Spotify surely did not do what it was asked: it refused, or the
/// request never went. A network error or a server error may have come
/// after it was done.
fn surely_not_done(error: &ApiError) -> bool {
    match error {
        ApiError::Status { status, .. } => (400..500).contains(status),
        ApiError::NotSignedIn
        | ApiError::RateLimited
        | ApiError::QuotaExhausted
        | ApiError::SignInExpired { .. }
        | ApiError::Busy => true,
        ApiError::Network(_) | ApiError::Decode(_) => false,
    }
}

/// Whether Spotify says the playlist is no more, so it can come back
/// only as a new one.
pub fn gone(error: &ApiError) -> bool {
    matches!(error.status(), Some(404 | 410))
}

/// Reads a playlist's details.
async fn playlist(route: &impl Route, id: &str) -> Result<Playlist, ApiError> {
    match route
        .call(ApiRequest::Playlist {
            id: id.to_string(),
            generation: 0,
        })
        .await
    {
        ApiResponse::Playlist { result, .. } => result,
        _ => Err(ApiError::Decode("the playlist could not be read".into())),
    }
}

/// Keeps a copy, then takes the playlist out of the library. Nothing is
/// taken out unless the copy was kept.
pub(crate) async fn recycle(route: &impl Route, dir: &Path, job: Recycle) -> ApiResponse {
    let Recycle {
        key,
        mut entry,
        mut snapshot_id,
        listed,
        cache,
    } = job;
    let id = entry.id.clone();
    let kept = async {
        if !listed {
            // Listed nowhere here: its name, cover and owner come from
            // Spotify, and so does a version its page file can match. If
            // they can't be read, no copy is kept.
            match playlist(route, &id).await {
                Ok(read) => {
                    entry.name = read.name;
                    entry.description = read.description.unwrap_or_default();
                    entry.owned = read.owner.id.as_deref() == Some(entry.account.as_str());
                    entry.owner_id = read.owner.id;
                    entry.public = read.public;
                    entry.collaborative = read.collaborative;
                    entry.cover_url = read.images.first().map(|image| image.url.clone());
                    snapshot_id = read.snapshot_id;
                }
                // No copy without its name and cover, so nothing is taken
                // out.
                Err(error) => return Err(error.to_string()),
            }
        }
        entry.songs = songs(route, cache, &id, snapshot_id.as_deref()).await?;
        entry.total = u32::try_from(entry.songs.len()).unwrap_or(u32::MAX);
        let cover = match entry.cover_url.as_deref() {
            Some(url) => route.cover(url).await,
            None => None,
        };
        entry.cover = cover.is_some();
        let dir = dir.to_path_buf();
        let key = key.clone();
        tokio::task::spawn_blocking(move || keep(&dir, &key, &entry, cover.as_deref()))
            .await
            .map_err(|error| error.to_string())?
            .map_err(|error| error.to_string())
    };
    if let Err(error) = kept.await {
        return ApiResponse::PlaylistNotRecycled { id, error };
    }
    let response = route
        .call(ApiRequest::FollowPlaylist {
            id: id.clone(),
            follow: false,
        })
        .await;
    if let ApiResponse::PlaylistFollowChanged {
        result: Err(error), ..
    } = &response
        && surely_not_done(error)
    {
        // Still in the library, so not in the bin. Only this copy goes:
        // an older one of the same playlist stays.
        let dir = dir.to_path_buf();
        let _ = tokio::task::spawn_blocking(move || remove(&dir, &key)).await;
    }
    response
}

/// The songs of a playlist in order: from its page file when that holds the
/// whole playlist at the version Spotify told this session, else read from
/// Spotify. Fewer songs than the playlist holds is an error.
async fn songs(
    route: &impl Route,
    cache: Option<PathBuf>,
    id: &str,
    snapshot_id: Option<&str>,
) -> Result<Vec<Song>, String> {
    if let (Some(cache), Some(snapshot_id)) = (cache, snapshot_id)
        && let Some(rows) = crate::backend::whole_cached_playlist(cache, snapshot_id).await
    {
        return Ok(rows.iter().filter_map(Song::from_row).collect());
    }
    let short = || "Spotify gave fewer songs than the playlist holds".to_string();
    let mut songs = Vec::new();
    // Rows read, songs or not, against what the playlist holds.
    let mut offset = 0u32;
    // A page each time; a playlist holds at most 10,000 songs.
    for _ in 0..1000 {
        match route
            .call(ApiRequest::PlaylistItems {
                id: id.to_string(),
                offset,
                generation: 0,
            })
            .await
        {
            ApiResponse::PlaylistItems {
                result: Ok(page), ..
            } => {
                let read = u32::try_from(page.items.len()).unwrap_or(u32::MAX);
                songs.extend(page.items.iter().filter_map(Song::from_row));
                offset = offset.saturating_add(read);
                if offset >= page.total && page.next.is_none() {
                    return Ok(songs);
                }
                if read == 0 {
                    return Err(short());
                }
            }
            ApiResponse::PlaylistItems {
                result: Err(error), ..
            } => return Err(error.to_string()),
            _ => return Err("the songs could not be read".into()),
        }
    }
    Err(short())
}

/// Reads the copy under `key` on a blocking thread, refusing one kept for
/// another account.
async fn read_own(dir: &Path, key: &str, account: &str) -> Result<Entry, ApiError> {
    let dir = dir.to_path_buf();
    let key = key.to_string();
    let entry = tokio::task::spawn_blocking(move || read(&dir, &key))
        .await
        .map_err(|error| ApiError::Decode(error.to_string()))?
        .map_err(|error| ApiError::Decode(error.to_string()))?;
    if entry.account != account {
        return Err(ApiError::NotSignedIn);
    }
    Ok(entry)
}

/// Removes the copy under `key` on a blocking thread.
async fn remove_copy(dir: &Path, key: &str) {
    let dir = dir.to_path_buf();
    let key = key.to_string();
    if let Ok(Err(error)) = tokio::task::spawn_blocking(move || remove(&dir, &key)).await {
        log::warn!("couldn't take a restored playlist out of the recycling bin: {error}");
    }
}

/// Follows a playlist again and checks Spotify still has it. Its copy
/// leaves the bin once it is back. A copy already being made again as a
/// new playlist goes on with that one instead.
pub(crate) async fn restore(route: &impl Route, dir: &Path, key: String, account: &str) -> ApiResponse {
    let entry = match read_own(dir, &key, account).await {
        Ok(entry) => entry,
        Err(error) => return ApiResponse::BinRestored { key, result: Err(error) },
    };
    if entry.remade_as.is_some() {
        let result = remake(route, dir, &key, entry).await;
        return ApiResponse::BinRecreated { key, result };
    }
    let followed = route
        .call(ApiRequest::FollowPlaylist {
            id: entry.id.clone(),
            follow: true,
        })
        .await;
    let result = match followed {
        ApiResponse::PlaylistFollowChanged { result: Err(error), .. } => Err(error),
        _ => playlist(route, &entry.id).await,
    };
    if result.is_ok() {
        remove_copy(dir, &key).await;
    }
    ApiResponse::BinRestored { key, result }
}

/// Makes a new playlist from a copy: its name, description and privacy,
/// its songs in order but for files on a computer, and its cover. The copy
/// stays in the bin until all of that is done, and notes how far it got,
/// so a second try goes on with the same new playlist.
pub(crate) async fn recreate(route: &impl Route, dir: &Path, key: String, account: &str) -> ApiResponse {
    let result = match read_own(dir, &key, account).await {
        Ok(entry) => remake(route, dir, &key, entry).await,
        Err(error) => Err(error),
    };
    ApiResponse::BinRecreated { key, result }
}

/// Writes how far a remake got on a blocking thread. A remake that can't
/// note its progress stops, so a second try never repeats what is done.
async fn note(dir: &Path, key: &str, entry: &Entry) -> Result<(), ApiError> {
    let dir = dir.to_path_buf();
    let key = key.to_string();
    let entry = entry.clone();
    tokio::task::spawn_blocking(move || save(&dir, &key, &entry))
        .await
        .map_err(|error| ApiError::Decode(error.to_string()))?
        .map_err(|error| {
            log::warn!("couldn't note how far a playlist was restored: {error}");
            ApiError::Decode(format!("couldn't note how far the playlist was restored: {error}"))
        })
}

/// The new playlist Spotify no longer has: forgotten, so the copy can be
/// made again as a new one.
async fn forget_remake(dir: &Path, key: &str, mut entry: Entry, error: ApiError) -> Result<Recreated, ApiError> {
    entry.remade_as = None;
    entry.songs_added = 0;
    entry.cover_done = false;
    note(dir, key, &entry).await?;
    Err(error)
}

async fn remake(route: &impl Route, dir: &Path, key: &str, mut entry: Entry) -> Result<Recreated, ApiError> {
    let playlist = match entry.remade_as.clone() {
        Some(playlist) => {
            // Going on with a playlist made before: it may have been taken
            // out of the library elsewhere since, so it is followed again.
            match route
                .call(ApiRequest::FollowPlaylist {
                    id: playlist.id.clone(),
                    follow: true,
                })
                .await
            {
                ApiResponse::PlaylistFollowChanged { result: Ok(()), .. } => {}
                ApiResponse::PlaylistFollowChanged {
                    result: Err(error), ..
                } => {
                    if gone(&error) {
                        return forget_remake(dir, key, entry, error).await;
                    }
                    return Err(error);
                }
                _ => return Err(ApiError::Decode("the playlist could not be followed".into())),
            }
            playlist
        }
        None => {
            let playlist = match route
                .call(ApiRequest::CreatePlaylist {
                    name: entry.name.clone(),
                    public: entry.public.unwrap_or(false),
                    description: crate::util::html_links(&entry.description).0,
                })
                .await
            {
                ApiResponse::PlaylistCreated(result) => result?,
                _ => return Err(ApiError::Decode("the playlist could not be made".into())),
            };
            // Noted at once, so nothing makes it a second time; unnoted,
            // nothing more is done.
            entry.remade_as = Some(playlist.clone());
            entry.songs_added = 0;
            entry.cover_done = false;
            note(dir, key, &entry).await?;
            playlist
        }
    };
    let uris: Vec<String> = entry
        .songs
        .iter()
        .filter(|song| !song.is_local)
        .map(|song| song.uri.clone())
        .collect();
    let local = entry.songs.len() - uris.len();
    entry.songs_added = entry.songs_added.min(uris.len());
    // A part at a time, each noted once Spotify has it, so a second try
    // adds only what isn't in yet.
    let mut error = None;
    while entry.songs_added < uris.len() {
        let part = &uris[entry.songs_added..uris.len().min(entry.songs_added + PLAYLIST_WRITE_LIMIT)];
        let (added, failed) = match route
            .call(ApiRequest::AddToPlaylist {
                playlist_id: playlist.id.clone(),
                playlist_name: entry.name.clone(),
                uris: part.to_vec(),
                position: None,
                write: 0,
            })
            .await
        {
            ApiResponse::PlaylistItemsChanged { result: Ok(_), .. } => (part.len(), None),
            ApiResponse::PlaylistItemsChanged {
                result: Err(error), ..
            } => (0, Some(error)),
            ApiResponse::PlaylistItemsPartly { done, error, .. } => (done.min(part.len()), Some(error)),
            _ => (0, Some(ApiError::Decode("the songs could not be added".into()))),
        };
        if added > 0 {
            entry.songs_added += added;
            note(dir, key, &entry).await?;
        }
        if let Some(failed) = failed {
            // A 404 for an add is not trusted alone: the new playlist is
            // forgotten only if reading it says it is gone too.
            if gone(&failed)
                && let Err(read) = self::playlist(route, &playlist.id).await
                && gone(&read)
            {
                return forget_remake(dir, key, entry, read).await;
            }
            error = Some(failed);
            break;
        }
    }
    // A cover Spotify drew from the songs comes back by itself.
    let drawn = entry
        .cover_url
        .as_deref()
        .is_some_and(|url| url.contains("mosaic.scdn.co"));
    if entry.cover && !drawn && !entry.cover_done {
        let file = {
            let dir = dir.to_path_buf();
            let key = key.to_string();
            tokio::task::spawn_blocking(move || {
                read_cover(&dir, &key).map(|bytes| crate::playlist_cover::prepare(&bytes))
            })
            .await
            .ok()
            .flatten()
        };
        match file {
            Some(Ok(cover)) => match route
                .call(ApiRequest::UploadPlaylistCover {
                    id: playlist.id.clone(),
                    request: 0,
                    previous_urls: Vec::new(),
                    cover,
                })
                .await
            {
                ApiResponse::PlaylistCoverUploaded {
                    result: Err(error), ..
                } => log::warn!("couldn't put the cover back on a restored playlist: {error}"),
                _ => entry.cover_done = true,
            },
            // A kept cover that can't be read can't be tried again.
            Some(Err(error)) => {
                log::warn!("couldn't read a kept cover: {error}");
                entry.cover_done = true;
            }
            None => entry.cover_done = true,
        }
    }
    let cover_missing = entry.cover && !drawn && !entry.cover_done;
    if entry.songs_added == uris.len() && !cover_missing {
        remove_copy(dir, key).await;
    } else {
        // The songs in are noted already; a cover not noted is only put
        // on again next time.
        let _ = note(dir, key, &entry).await;
    }
    Ok(Recreated {
        playlist,
        songs: uris.len(),
        added: entry.songs_added,
        local,
        error,
        cover_missing,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(id: &str) -> RootlistEntry {
        RootlistEntry::FolderStart {
            id: id.into(),
            name: format!("Folder {id}"),
        }
    }

    fn playlist(uri: &str) -> RootlistEntry {
        RootlistEntry::Playlist(uri.into())
    }

    fn tree() -> Vec<RootlistEntry> {
        vec![
            playlist("a"),
            folder("f"),
            playlist("b"),
            folder("g"),
            playlist("c"),
            RootlistEntry::FolderEnd,
            playlist("d"),
            RootlistEntry::FolderEnd,
            playlist("e"),
        ]
    }

    /// A playlist's spot names its folder and the playlist above it at the
    /// same depth, passing over a folder in between.
    #[test]
    fn a_spot_names_the_folder_and_the_playlist_above() {
        let tree = tree();
        assert_eq!(
            spot_in(&tree, "d"),
            Spot {
                folder: Some("f".into()),
                folder_name: Some("Folder f".into()),
                previous: Some("b".into()),
            }
        );
        assert_eq!(
            spot_in(&tree, "b"),
            Spot {
                folder: Some("f".into()),
                folder_name: Some("Folder f".into()),
                previous: None,
            }
        );
        assert_eq!(
            spot_in(&tree, "e"),
            Spot {
                folder: None,
                folder_name: None,
                previous: Some("a".into()),
            }
        );
        assert_eq!(spot_in(&tree, "missing"), Spot::default());
    }

    /// Back after the playlist above it; at the top of its folder when that
    /// playlist is gone; at the top of the library, said, when the folder
    /// is gone too.
    #[test]
    fn a_playlist_goes_back_after_its_neighbor_or_into_its_folder() {
        let tree = tree();
        let spot = Spot {
            folder: Some("f".into()),
            folder_name: Some("Folder f".into()),
            previous: Some("b".into()),
        };
        assert_eq!(
            place_back(&tree, &spot),
            (Place::AfterPlaylist("b".into()), false)
        );
        let spot = Spot {
            previous: Some("gone".into()),
            ..spot
        };
        assert_eq!(place_back(&tree, &spot), (Place::InFolder("f".into()), false));
        let spot = Spot {
            folder: Some("gone".into()),
            ..spot
        };
        assert_eq!(place_back(&tree, &spot), (Place::Start, true));
        assert_eq!(place_back(&tree, &Spot::default()), (Place::Start, false));
    }

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "sirensong-recycle-bin-{name}-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    const ME: &str = "me";

    fn entry(id: &str, deleted_at: i64) -> Entry {
        Entry {
            id: id.into(),
            account: ME.into(),
            uri: format!("spotify:playlist:{id}"),
            name: format!("Playlist {id}"),
            deleted_at,
            songs: vec![
                Song {
                    uri: "spotify:track:one".into(),
                    ..Song::default()
                },
                Song {
                    uri: "spotify:local:a:b:c:1".into(),
                    is_local: true,
                    ..Song::default()
                },
            ],
            ..Entry::default()
        }
    }

    /// Makes a file look `age` old.
    fn age_file(path: &Path, age: std::time::Duration) {
        std::fs::File::options()
            .write(true)
            .open(path)
            .unwrap()
            .set_modified(std::time::SystemTime::now() - age)
            .unwrap();
    }

    /// The bin lists newest first, with song and local file counts and the
    /// kept cover, each copy under its own key.
    #[test]
    fn the_bin_lists_newest_first_with_covers() {
        let dir = temp_dir("list");
        let now = 1_000 * DAY;
        keep(&dir, "old-1", &entry("old", now - 5 * DAY), None).unwrap();
        let mut new = entry("new", now - DAY);
        new.cover = true;
        keep(&dir, "new-1", &new, Some(&[1, 2, 3])).unwrap();
        let shown = list(&dir, ME, false, &[], now);
        assert_eq!(
            shown
                .iter()
                .map(|item| (item.key.as_str(), item.id.as_str()))
                .collect::<Vec<_>>(),
            [("new-1", "new"), ("old-1", "old")]
        );
        assert_eq!((shown[0].songs, shown[0].local), (2, 1));
        assert_eq!(shown[0].cover.as_ref().unwrap().1.as_ref(), &[1, 2, 3]);
        assert!(shown[1].cover.is_none());
        assert_eq!(read(&dir, "old-1").unwrap(), entry("old", now - 5 * DAY));
        remove(&dir, "new-1").unwrap();
        assert!(read_cover(&dir, "new-1").is_none());
        let _ = std::fs::remove_dir_all(dir);
    }

    /// Each account sees only its own copies; a key can't reach outside
    /// the bin folder.
    #[test]
    fn an_account_sees_only_its_own_copies() {
        let dir = temp_dir("accounts");
        keep(&dir, "mine-1", &entry("mine", 5), None).unwrap();
        let theirs = Entry {
            account: "someone-else".into(),
            ..entry("theirs", 6)
        };
        keep(&dir, "theirs-1", &theirs, None).unwrap();
        let ids = |account: &str| {
            list(&dir, account, true, &[], 10)
                .into_iter()
                .map(|shown| shown.id)
                .collect::<Vec<_>>()
        };
        assert_eq!(ids(ME), ["mine"]);
        assert_eq!(ids("someone-else"), ["theirs"]);
        assert!(read(&dir, "theirs-1").is_ok(), "not removed by another account");
        for key in ["../x", "a/b", "", ".hidden", "a\\b"] {
            assert!(!valid_key(key), "{key}");
            assert!(keep(&dir, key, &entry("x", 1), None).is_err());
            assert!(remove(&dir, key).is_err());
        }
        assert!(valid_key(&key_for("37i9dQZF1DXcBWIGoYBM5M", 1_700_000_000_123)));
        assert!(valid_key(&key_for("|-|odd|-|", 1)));
        let _ = std::fs::remove_dir_all(dir);
    }

    /// A copy is never written over: the same playlist deleted again keeps
    /// both copies.
    #[test]
    fn a_copy_is_never_overwritten() {
        let dir = temp_dir("overwrite");
        keep(&dir, "p-1", &entry("p", 1), None).unwrap();
        let error = keep(&dir, "p-1", &entry("p", 2), None).unwrap_err();
        assert_eq!(error.kind(), std::io::ErrorKind::AlreadyExists);
        assert_eq!(read(&dir, "p-1").unwrap().deleted_at, 1);
        keep(&dir, "p-2", &entry("p", 2), None).unwrap();
        assert_eq!(list(&dir, ME, false, &[], 10).len(), 2);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// Copies older than 90 days go only when pruning. A cover left on its
    /// own goes once an hour old, so one being written now stays.
    #[test]
    fn old_copies_go_only_when_pruning() {
        let dir = temp_dir("prune");
        let now = jiff::Timestamp::now().as_second();
        keep(&dir, "old-1", &entry("old", now - 91 * DAY), Some(&[9])).unwrap();
        keep(&dir, "recent-1", &entry("recent", now - 89 * DAY), None).unwrap();
        fastframe_file::write(&dir.join("lost.jpg"), [7]).unwrap();
        fastframe_file::write(&dir.join("new.jpg"), [8]).unwrap();
        age_file(&dir.join("lost.jpg"), std::time::Duration::from_secs(2 * 60 * 60));
        assert_eq!(list(&dir, ME, false, &[], now).len(), 2, "kept forever");
        let left = list(&dir, ME, true, &[], now);
        assert_eq!(
            left.iter().map(|item| item.id.as_str()).collect::<Vec<_>>(),
            ["recent"]
        );
        assert!(read(&dir, "old-1").is_err());
        assert!(read_cover(&dir, "old-1").is_none());
        assert!(!dir.join("lost.jpg").exists());
        assert!(dir.join("new.jpg").exists(), "a cover being written stays");
        let _ = std::fs::remove_dir_all(dir);
    }

    /// A prune never takes a copy being made again as a new playlist, nor
    /// one being put back; turned off, it counts and takes old copies in
    /// every account's folder.
    #[test]
    fn a_prune_spares_remakes_and_restores_and_reaches_every_account() {
        let root = temp_dir("prune-all");
        let now = jiff::Timestamp::now().as_second();
        let old = now - 91 * DAY;
        let mine = root.join(ME);
        let theirs = root.join("someone-else");
        keep(&mine, "plain-1", &entry("plain", old), None).unwrap();
        let remade = Entry {
            remade_as: Some(Playlist::default()),
            ..entry("remade", old)
        };
        keep(&mine, "remade-1", &remade, None).unwrap();
        keep(&mine, "back-1", &entry("back", old), None).unwrap();
        keep(&mine, "new-1", &entry("new", now), None).unwrap();
        let other = Entry {
            account: "someone-else".into(),
            ..entry("other", old)
        };
        keep(&theirs, "other-1", &other, None).unwrap();
        let held = ["back-1".to_string()];
        assert_eq!(expired_everywhere(&root, &held, now, false), 2);
        assert!(read(&theirs, "other-1").is_ok(), "only counted");
        assert_eq!(expired_everywhere(&root, &held, now, true), 2);
        assert!(read(&theirs, "other-1").is_err());
        let mut left: Vec<String> = list(&mine, ME, true, &held, now)
            .into_iter()
            .map(|shown| shown.key)
            .collect();
        left.sort();
        assert_eq!(left, ["back-1", "new-1", "remade-1"]);
        let _ = std::fs::remove_dir_all(root);
    }

    /// A file that isn't a copy is never listed, and goes when pruning once
    /// a day old. A copy without its time takes the file's.
    #[test]
    fn broken_files_go_once_a_day_old_and_a_missing_time_is_the_files() {
        let dir = temp_dir("broken");
        std::fs::create_dir_all(&dir).unwrap();
        let now = jiff::Timestamp::now().as_second();
        std::fs::write(dir.join("new-1.json"), b"{ not json").unwrap();
        std::fs::write(dir.join("old-1.json"), b"{ not json").unwrap();
        std::fs::write(dir.join("noid-1.json"), b"{}").unwrap();
        age_file(&dir.join("old-1.json"), std::time::Duration::from_secs(2 * DAY as u64));
        age_file(&dir.join("noid-1.json"), std::time::Duration::from_secs(2 * DAY as u64));
        let untimed = Entry {
            deleted_at: 0,
            ..entry("untimed", 0)
        };
        keep(&dir, "untimed-1", &untimed, None).unwrap();
        age_file(&dir.join("untimed-1.json"), std::time::Duration::from_secs(3 * DAY as u64));
        assert_eq!(list(&dir, ME, false, &[], now).len(), 1);
        assert!(dir.join("old-1.json").exists(), "only pruning removes");
        let shown = list(&dir, ME, true, &[], now);
        assert_eq!(shown.len(), 1);
        assert_eq!(shown[0].key, "untimed-1");
        assert!((now - 3 * DAY - shown[0].deleted_at).abs() < 60, "{}", shown[0].deleted_at);
        assert!(dir.join("new-1.json").exists(), "too new to go");
        assert!(!dir.join("old-1.json").exists());
        assert!(!dir.join("noid-1.json").exists());
        let _ = std::fs::remove_dir_all(dir);
    }

    /// Answers each request from a list, in order, and notes what it was
    /// asked; a note of what was on disk goes with each.
    struct Fake {
        answers: std::sync::Mutex<std::collections::VecDeque<ApiResponse>>,
        asked: std::sync::Mutex<Vec<(ApiRequest, bool)>>,
        watch: PathBuf,
        cover: Option<Arc<[u8]>>,
    }

    impl Fake {
        fn new(watch: PathBuf, answers: Vec<ApiResponse>) -> Self {
            Self {
                answers: std::sync::Mutex::new(answers.into()),
                asked: std::sync::Mutex::new(Vec::new()),
                watch,
                cover: None,
            }
        }

        fn asked(&self) -> Vec<(ApiRequest, bool)> {
            self.asked.lock().unwrap().clone()
        }

        fn requests(&self) -> Vec<ApiRequest> {
            self.asked().into_iter().map(|(request, _)| request).collect()
        }
    }

    impl Route for Fake {
        async fn call(&self, request: ApiRequest) -> ApiResponse {
            let kept = self.watch.exists();
            self.asked.lock().unwrap().push((request, kept));
            self.answers
                .lock()
                .unwrap()
                .pop_front()
                .expect("an answer for each request")
        }

        async fn cover(&self, _url: &str) -> Option<Arc<[u8]>> {
            self.cover.clone()
        }
    }

    fn page(uris: &[&str], offset: u32, total: u32) -> ApiResponse {
        ApiResponse::PlaylistItems {
            id: "p".into(),
            offset,
            generation: 0,
            result: Ok(crate::api::models::Page {
                items: uris
                    .iter()
                    .map(|uri| PlaylistItem {
                        is_local: uri.starts_with("spotify:local:"),
                        track: (!uri.is_empty()).then(|| {
                            crate::api::models::PlayableItem::Track(crate::api::models::Track {
                                uri: (*uri).into(),
                                ..Default::default()
                            })
                        }),
                        ..Default::default()
                    })
                    .collect(),
                total,
                limit: 2,
                offset,
                next: None,
            }),
        }
    }

    fn unfollowed(result: crate::backend::ApiResult<()>) -> ApiResponse {
        ApiResponse::PlaylistFollowChanged {
            id: "p".into(),
            followed: false,
            result,
        }
    }

    fn job(key: &str, entry: Entry) -> Recycle {
        Recycle {
            key: key.into(),
            entry,
            snapshot_id: None,
            listed: true,
            cache: None,
        }
    }

    fn status(status: u16) -> ApiError {
        ApiError::Status {
            status,
            message: "No".into(),
        }
    }

    /// Without a page file the songs are read page by page, a row with no
    /// song counting as read; the copy and cover are on disk before the
    /// playlist is taken out.
    #[tokio::test]
    async fn the_copy_is_kept_before_the_playlist_is_taken_out() {
        let dir = temp_dir("recycle");
        let mut route = Fake::new(
            json_file(&dir, "p-1"),
            vec![
                page(&["spotify:track:1", "spotify:local:x:y:z:2"], 0, 4),
                page(&["", "spotify:track:3"], 2, 4),
                unfollowed(Ok(())),
            ],
        );
        route.cover = Some(Arc::from(vec![4u8, 5]));
        let mut kept = entry("p", 77);
        kept.songs.clear();
        kept.cover_url = Some("https://i.scdn.co/image/p".into());
        let response = recycle(&route, &dir, job("p-1", kept)).await;
        assert!(matches!(
            response,
            ApiResponse::PlaylistFollowChanged { result: Ok(()), .. }
        ));
        let asked = route.asked();
        assert_eq!(asked.len(), 3);
        assert!(matches!(
            asked[2],
            (ApiRequest::FollowPlaylist { follow: false, .. }, true)
        ));
        assert!(!asked[0].1, "nothing kept before the songs were read");
        let entry = read(&dir, "p-1").unwrap();
        assert_eq!(
            entry
                .songs
                .iter()
                .map(|song| (song.uri.as_str(), song.is_local))
                .collect::<Vec<_>>(),
            [
                ("spotify:track:1", false),
                ("spotify:local:x:y:z:2", true),
                ("spotify:track:3", false)
            ]
        );
        assert_eq!(entry.total, 3);
        assert!(entry.cover);
        assert_eq!(read_cover(&dir, "p-1").unwrap(), [4, 5]);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// Fewer songs than the playlist holds, from a page that comes back
    /// empty, is no copy, so nothing is taken out.
    #[tokio::test]
    async fn a_short_read_keeps_no_copy_and_takes_nothing_out() {
        let dir = temp_dir("short");
        let route = Fake::new(
            json_file(&dir, "p-1"),
            vec![page(&["spotify:track:1"], 0, 3), page(&[], 1, 3)],
        );
        let response = recycle(&route, &dir, job("p-1", entry("p", 1))).await;
        assert!(matches!(response, ApiResponse::PlaylistNotRecycled { .. }));
        assert_eq!(route.asked().len(), 2, "no removal");
        assert!(read(&dir, "p-1").is_err());
        let _ = std::fs::remove_dir_all(dir);
    }

    /// A copy that cannot be made leaves the playlist where it is. A
    /// removal Spotify refuses takes this copy back out of the bin, but not
    /// an older one of the same playlist; one that may have gone through,
    /// a network or server error, keeps it.
    #[tokio::test]
    async fn no_copy_no_removal_and_only_a_refused_removal_drops_the_copy() {
        let dir = temp_dir("refused");
        // A file where the bin folder should be: nothing can be written.
        let blocked = dir.join("blocked");
        fastframe_file::write(&blocked, b"x").unwrap();
        let route = Fake::new(json_file(&blocked, "p-1"), vec![page(&[], 0, 0)]);
        let response = recycle(&route, &blocked, job("p-1", entry("p", 1))).await;
        assert!(matches!(
            response,
            ApiResponse::PlaylistNotRecycled { ref id, .. } if id == "p"
        ));
        assert!(
            route
                .requests()
                .iter()
                .all(|request| !matches!(request, ApiRequest::FollowPlaylist { .. })),
            "not taken out"
        );

        keep(&dir, "p-0", &entry("p", 0), None).unwrap();
        for (key, error) in [("p-1", ApiError::RateLimited), ("p-2", status(403))] {
            let route = Fake::new(
                json_file(&dir, key),
                vec![page(&[], 0, 0), unfollowed(Err(error))],
            );
            let response = recycle(&route, &dir, job(key, entry("p", 1))).await;
            assert!(matches!(
                response,
                ApiResponse::PlaylistFollowChanged { result: Err(_), .. }
            ));
            assert!(read(&dir, key).is_err(), "{key}");
        }
        assert!(read(&dir, "p-0").is_ok(), "the older copy stays");

        for (key, error) in [
            ("p-3", ApiError::Network("reset".into())),
            ("p-4", status(502)),
        ] {
            let route = Fake::new(
                json_file(&dir, key),
                vec![page(&[], 0, 0), unfollowed(Err(error))],
            );
            recycle(&route, &dir, job(key, entry("p", 1))).await;
            assert!(read(&dir, key).is_ok(), "{key} may be gone, so its copy stays");
        }
        let _ = std::fs::remove_dir_all(dir);
    }

    /// A page file holding the whole playlist at the version Spotify told
    /// this session gives the songs without asking Spotify; with another
    /// version, or none told, the songs are read.
    #[tokio::test]
    async fn a_whole_page_file_of_the_version_told_gives_the_songs() {
        let dir = temp_dir("cache");
        let cache = dir.join("pages").join("p.json");
        let rows = |uris: &[&str]| -> Vec<PlaylistItem> {
            uris.iter()
                .map(|uri| PlaylistItem {
                    added_at: Some("2026-01-02T03:04:05Z".into()),
                    track: Some(crate::api::models::PlayableItem::Track(
                        crate::api::models::Track {
                            uri: (*uri).into(),
                            ..Default::default()
                        },
                    )),
                    ..Default::default()
                })
                .collect()
        };
        crate::backend::write_whole_playlist_cache(
            cache.clone(),
            "s1",
            rows(&["spotify:track:b", "spotify:track:a"]),
        )
        .await;
        let route = Fake::new(json_file(&dir, "p-1"), vec![unfollowed(Ok(()))]);
        let with = |key: &str, snapshot: Option<&str>| Recycle {
            snapshot_id: snapshot.map(str::to_string),
            cache: Some(cache.clone()),
            ..job(key, entry("p", 1))
        };
        recycle(&route, &dir, with("p-1", Some("s1"))).await;
        assert_eq!(route.asked().len(), 1, "only the removal was sent");
        let kept = read(&dir, "p-1").unwrap();
        assert_eq!(
            kept.songs
                .iter()
                .map(|song| (song.uri.as_str(), song.added_at.as_deref()))
                .collect::<Vec<_>>(),
            [
                ("spotify:track:b", Some("2026-01-02T03:04:05Z")),
                ("spotify:track:a", Some("2026-01-02T03:04:05Z"))
            ]
        );

        for (key, snapshot) in [("p-2", Some("s2")), ("p-3", None)] {
            let route = Fake::new(
                json_file(&dir, key),
                vec![page(&["spotify:track:c"], 0, 1), unfollowed(Ok(()))],
            );
            recycle(&route, &dir, with(key, snapshot)).await;
            assert!(matches!(
                route.asked()[0].0,
                ApiRequest::PlaylistItems { offset: 0, .. }
            ));
            assert_eq!(read(&dir, key).unwrap().songs.len(), 1);
        }
        let _ = std::fs::remove_dir_all(dir);
    }

    /// A playlist listed nowhere here gets its name, cover and owner from
    /// Spotify before its songs are read.
    #[tokio::test]
    async fn a_playlist_listed_nowhere_is_read_for_its_name_and_cover() {
        let dir = temp_dir("unlisted");
        let read_back = Playlist {
            id: "p".into(),
            name: "Night drive".into(),
            images: vec![crate::api::models::Image {
                url: "https://i.scdn.co/image/n".into(),
                ..Default::default()
            }],
            owner: crate::api::models::Owner {
                id: Some(ME.into()),
                ..Default::default()
            },
            ..Playlist::default()
        };
        let mut route = Fake::new(
            json_file(&dir, "p-1"),
            vec![
                ApiResponse::Playlist {
                    id: "p".into(),
                    generation: 0,
                    result: Ok(read_back),
                },
                page(&["spotify:track:1"], 0, 1),
                unfollowed(Ok(())),
            ],
        );
        route.cover = Some(Arc::from(vec![1u8]));
        let bare = Entry {
            name: String::new(),
            songs: Vec::new(),
            ..entry("p", 1)
        };
        recycle(
            &route,
            &dir,
            Recycle {
                listed: false,
                ..job("p-1", bare)
            },
        )
        .await;
        let kept = read(&dir, "p-1").unwrap();
        assert_eq!(kept.name, "Night drive");
        assert!(kept.owned);
        assert!(kept.cover);
        assert_eq!(kept.cover_url.as_deref(), Some("https://i.scdn.co/image/n"));
        let _ = std::fs::remove_dir_all(dir);
    }

    fn follow_answer(result: crate::backend::ApiResult<()>) -> ApiResponse {
        ApiResponse::PlaylistFollowChanged {
            id: "p".into(),
            followed: true,
            result,
        }
    }

    fn read_answer(result: crate::backend::ApiResult<Playlist>) -> ApiResponse {
        ApiResponse::Playlist {
            id: "p".into(),
            generation: 0,
            result,
        }
    }

    /// Put back: followed again and read; the copy leaves the bin. Refused
    /// or gone, or a copy for another account: the copy stays.
    #[tokio::test]
    async fn restoring_follows_again_and_empties_the_entry() {
        let dir = temp_dir("restore");
        keep(&dir, "p-1", &entry("p", 1), None).unwrap();
        let back = Playlist {
            id: "p".into(),
            ..Playlist::default()
        };
        let route = Fake::new(
            json_file(&dir, "p-1"),
            vec![follow_answer(Ok(())), read_answer(Ok(back))],
        );
        let response = restore(&route, &dir, "p-1".into(), ME).await;
        assert!(matches!(response, ApiResponse::BinRestored { result: Ok(_), .. }));
        assert!(matches!(
            &route.asked()[0].0,
            ApiRequest::FollowPlaylist { id, follow: true } if id == "p"
        ));
        assert!(read(&dir, "p-1").is_err());

        keep(&dir, "p-1", &entry("p", 1), None).unwrap();
        // Followed, but the read says it is gone; or the follow is turned
        // away. Either way the copy stays.
        for answers in [
            vec![follow_answer(Ok(())), read_answer(Err(status(404)))],
            vec![follow_answer(Err(status(403)))],
        ] {
            let route = Fake::new(json_file(&dir, "p-1"), answers);
            let response = restore(&route, &dir, "p-1".into(), ME).await;
            assert!(matches!(response, ApiResponse::BinRestored { result: Err(_), .. }));
            assert!(read(&dir, "p-1").is_ok());
        }

        let route = Fake::new(json_file(&dir, "p-1"), Vec::new());
        let response = restore(&route, &dir, "p-1".into(), "someone-else").await;
        assert!(matches!(
            response,
            ApiResponse::BinRestored {
                result: Err(ApiError::NotSignedIn),
                ..
            }
        ));
        assert!(route.asked().is_empty(), "nothing sent for another account's copy");
        let response = recreate(&route, &dir, "p-1".into(), "someone-else").await;
        assert!(matches!(response, ApiResponse::BinRecreated { result: Err(_), .. }));
        assert!(route.asked().is_empty());
        let _ = std::fs::remove_dir_all(dir);
    }

    fn made() -> Playlist {
        Playlist {
            id: "n".into(),
            uri: "spotify:playlist:n".into(),
            ..Playlist::default()
        }
    }

    fn added(result: crate::backend::ApiResult<Option<String>>) -> ApiResponse {
        ApiResponse::PlaylistItemsChanged {
            id: "n".into(),
            write: 0,
            message: String::new(),
            result,
        }
    }

    fn partly(done: usize) -> ApiResponse {
        ApiResponse::PlaylistItemsPartly {
            id: "n".into(),
            write: 0,
            message: String::new(),
            done,
            snapshot: None,
            error: ApiError::RateLimited,
        }
    }

    fn three_songs() -> Entry {
        let mut kept = entry("p", 1);
        kept.public = Some(true);
        kept.description = "Mixed <a href=\"spotify:user:x\">by me</a>".into();
        kept.songs.push(Song {
            uri: "spotify:track:two".into(),
            ..Song::default()
        });
        kept.songs.push(Song {
            uri: "spotify:track:three".into(),
            ..Song::default()
        });
        kept
    }

    /// Made again: its name, privacy and plain description, then its songs
    /// in order without local files. The new playlist is noted at once; a
    /// second try goes on with it, adding only the songs not yet in, and
    /// never makes another.
    #[tokio::test]
    async fn recreating_goes_on_with_the_same_new_playlist() {
        let dir = temp_dir("recreate");
        keep(&dir, "p-1", &three_songs(), None).unwrap();
        let route = Fake::new(
            json_file(&dir, "p-1"),
            vec![ApiResponse::PlaylistCreated(Ok(made())), partly(1)],
        );
        let ApiResponse::BinRecreated {
            result: Ok(recreated),
            ..
        } = recreate(&route, &dir, "p-1".into(), ME).await
        else {
            panic!("made again");
        };
        assert_eq!(
            (recreated.songs, recreated.added, recreated.local),
            (3, 1, 1)
        );
        let asked = route.requests();
        assert!(matches!(
            &asked[0],
            ApiRequest::CreatePlaylist { name, public: true, description }
                if name == "Playlist p" && description == "Mixed by me"
        ));
        assert!(matches!(
            &asked[1],
            ApiRequest::AddToPlaylist { playlist_id, uris, .. }
                if playlist_id == "n"
                    && uris == &["spotify:track:one", "spotify:track:two", "spotify:track:three"]
        ));
        let noted = read(&dir, "p-1").expect("kept while songs are missing");
        assert_eq!(noted.remade_as.as_ref().map(|made| made.id.as_str()), Some("n"));
        assert_eq!(noted.songs_added, 1);

        // Tried again, by Restore: the new playlist followed again (it
        // may have been taken out elsewhere), no new playlist, the rest of
        // the songs; then the copy goes.
        let route = Fake::new(
            json_file(&dir, "p-1"),
            vec![follow_answer(Ok(())), added(Ok(None))],
        );
        let ApiResponse::BinRecreated {
            result: Ok(recreated),
            ..
        } = restore(&route, &dir, "p-1".into(), ME).await
        else {
            panic!("went on with the remake");
        };
        assert_eq!(recreated.playlist.id, "n");
        assert_eq!((recreated.songs, recreated.added), (3, 3));
        assert!(matches!(
            route.requests().as_slice(),
            [
                ApiRequest::FollowPlaylist { id: followed, follow: true },
                ApiRequest::AddToPlaylist { playlist_id, uris, .. },
            ] if followed == "n"
                && playlist_id == "n"
                && uris == &["spotify:track:two", "spotify:track:three"]
        ));
        assert!(read(&dir, "p-1").is_err(), "emptied once whole");
        let _ = std::fs::remove_dir_all(dir);
    }

    /// Made, but no song would go in: the new playlist is noted, and the
    /// next try adds every song to it.
    #[tokio::test]
    async fn a_failed_add_after_making_it_goes_on_with_the_same_playlist() {
        let dir = temp_dir("recreate-add");
        keep(&dir, "p-1", &three_songs(), None).unwrap();
        let route = Fake::new(
            json_file(&dir, "p-1"),
            vec![
                ApiResponse::PlaylistCreated(Ok(made())),
                added(Err(ApiError::Network("reset".into()))),
            ],
        );
        let ApiResponse::BinRecreated {
            result: Ok(recreated),
            ..
        } = recreate(&route, &dir, "p-1".into(), ME).await
        else {
            panic!("made");
        };
        assert_eq!(recreated.added, 0);
        assert!(recreated.error.is_some());
        let route = Fake::new(
            json_file(&dir, "p-1"),
            vec![follow_answer(Ok(())), added(Ok(None))],
        );
        recreate(&route, &dir, "p-1".into(), ME).await;
        assert!(matches!(
            route.requests().as_slice(),
            [ApiRequest::FollowPlaylist { .. }, ApiRequest::AddToPlaylist { playlist_id, uris, .. }]
                if playlist_id == "n" && uris.len() == 3
        ));
        assert!(read(&dir, "p-1").is_err());
        let _ = std::fs::remove_dir_all(dir);
    }

    /// A cover Spotify wouldn't take keeps the copy; the next try puts
    /// back only the cover.
    #[tokio::test]
    async fn a_cover_that_failed_is_tried_again_alone() {
        let dir = temp_dir("recreate-cover");
        let mut jpeg = std::io::Cursor::new(Vec::new());
        image::RgbImage::from_pixel(8, 8, image::Rgb([30, 50, 70]))
            .write_to(&mut jpeg, image::ImageFormat::Jpeg)
            .unwrap();
        let mut kept = entry("p", 1);
        kept.cover = true;
        kept.cover_url = Some("https://i.scdn.co/image/p".into());
        keep(&dir, "p-1", &kept, Some(jpeg.get_ref())).unwrap();
        let uploaded = |result: crate::backend::ApiResult<()>| ApiResponse::PlaylistCoverUploaded {
            id: "n".into(),
            request: 0,
            previous_urls: Vec::new(),
            cover: crate::playlist_cover::prepare(jpeg.get_ref()).unwrap(),
            result,
        };
        let route = Fake::new(
            json_file(&dir, "p-1"),
            vec![
                ApiResponse::PlaylistCreated(Ok(made())),
                added(Ok(None)),
                uploaded(Err(status(500))),
            ],
        );
        let ApiResponse::BinRecreated {
            result: Ok(recreated),
            ..
        } = recreate(&route, &dir, "p-1".into(), ME).await
        else {
            panic!("made");
        };
        assert_eq!((recreated.songs, recreated.added), (1, 1));
        assert!(recreated.cover_missing);
        let noted = read(&dir, "p-1").expect("kept for its cover");
        assert!(noted.remade_as.is_some() && !noted.cover_done);

        let route = Fake::new(
            json_file(&dir, "p-1"),
            vec![follow_answer(Ok(())), uploaded(Ok(()))],
        );
        let ApiResponse::BinRecreated {
            result: Ok(recreated),
            ..
        } = restore(&route, &dir, "p-1".into(), ME).await
        else {
            panic!("went on");
        };
        assert!(!recreated.cover_missing);
        assert!(matches!(
            route.requests().as_slice(),
            [ApiRequest::FollowPlaylist { .. }, ApiRequest::UploadPlaylistCover { id, .. }] if id == "n"
        ));
        assert!(read(&dir, "p-1").is_err());
        let _ = std::fs::remove_dir_all(dir);
    }

    /// Songs go in a part at a time, each part noted once Spotify has it:
    /// a part that fails leaves the parts before it counted, and the next
    /// try starts after them.
    #[tokio::test]
    async fn songs_are_added_and_noted_a_part_at_a_time() {
        let dir = temp_dir("recreate-parts");
        let count = PLAYLIST_WRITE_LIMIT * 2 + 5;
        let many = Entry {
            songs: (0..count)
                .map(|n| Song {
                    uri: format!("spotify:track:{n}"),
                    ..Song::default()
                })
                .collect(),
            ..entry("p", 1)
        };
        keep(&dir, "p-1", &many, None).unwrap();
        let route = Fake::new(
            json_file(&dir, "p-1"),
            vec![
                ApiResponse::PlaylistCreated(Ok(made())),
                added(Ok(None)),
                added(Err(status(500))),
            ],
        );
        let ApiResponse::BinRecreated {
            result: Ok(recreated),
            ..
        } = recreate(&route, &dir, "p-1".into(), ME).await
        else {
            panic!("made");
        };
        assert_eq!((recreated.songs, recreated.added), (count, PLAYLIST_WRITE_LIMIT));
        let sizes: Vec<usize> = route
            .requests()
            .iter()
            .filter_map(|request| match request {
                ApiRequest::AddToPlaylist { uris, .. } => Some(uris.len()),
                _ => None,
            })
            .collect();
        assert_eq!(sizes, [PLAYLIST_WRITE_LIMIT, PLAYLIST_WRITE_LIMIT]);
        assert_eq!(read(&dir, "p-1").unwrap().songs_added, PLAYLIST_WRITE_LIMIT);

        let route = Fake::new(
            json_file(&dir, "p-1"),
            vec![follow_answer(Ok(())), added(Ok(None)), added(Ok(None))],
        );
        recreate(&route, &dir, "p-1".into(), ME).await;
        let asked = route.requests();
        assert!(matches!(
            &asked[1],
            ApiRequest::AddToPlaylist { uris, .. }
                if uris.len() == PLAYLIST_WRITE_LIMIT
                    && uris[0] == format!("spotify:track:{PLAYLIST_WRITE_LIMIT}")
        ));
        assert!(matches!(&asked[2], ApiRequest::AddToPlaylist { uris, .. } if uris.len() == 5));
        assert!(read(&dir, "p-1").is_err(), "emptied once whole");
        let _ = std::fs::remove_dir_all(dir);
    }

    /// The new playlist gone from Spotify when going on with it: it is
    /// forgotten, for good, so the copy can be made again as a new one.
    #[tokio::test]
    async fn a_remade_playlist_gone_since_is_forgotten() {
        let dir = temp_dir("recreate-gone");
        let mut half = three_songs();
        half.remade_as = Some(made());
        half.songs_added = 1;
        keep(&dir, "p-1", &half, None).unwrap();
        let route = Fake::new(json_file(&dir, "p-1"), vec![follow_answer(Err(status(404)))]);
        let ApiResponse::BinRecreated {
            result: Err(error), ..
        } = restore(&route, &dir, "p-1".into(), ME).await
        else {
            panic!("gone");
        };
        assert!(gone(&error));
        assert_eq!(route.requests().len(), 1, "nothing added");
        let noted = read(&dir, "p-1").expect("the copy stays");
        assert!(noted.remade_as.is_none());
        assert_eq!(noted.songs_added, 0);

        // Gone while adding: forgotten the same way.
        half.songs_added = 0;
        let mut again = half.clone();
        again.remade_as = Some(made());
        std::fs::remove_file(json_file(&dir, "p-1")).unwrap();
        keep(&dir, "p-1", &again, None).unwrap();
        // Gone while adding, and reading it says so too: forgotten the
        // same way. An add's 404 alone, with the playlist still readable,
        // keeps it and what went in.
        let route = Fake::new(
            json_file(&dir, "p-1"),
            vec![
                follow_answer(Ok(())),
                added(Err(status(404))),
                read_answer(Ok(made())),
            ],
        );
        let ApiResponse::BinRecreated {
            result: Ok(recreated),
            ..
        } = recreate(&route, &dir, "p-1".into(), ME).await
        else {
            panic!("kept");
        };
        assert!(recreated.error.as_ref().is_some_and(gone));
        assert!(matches!(
            route.requests().last(),
            Some(ApiRequest::Playlist { id, .. }) if id == "n"
        ));
        let kept = read(&dir, "p-1").unwrap();
        assert_eq!(kept.remade_as.map(|made| made.id).as_deref(), Some("n"));
        let route = Fake::new(
            json_file(&dir, "p-1"),
            vec![
                follow_answer(Ok(())),
                added(Err(status(410))),
                read_answer(Err(status(404))),
            ],
        );
        let ApiResponse::BinRecreated {
            result: Err(error), ..
        } = recreate(&route, &dir, "p-1".into(), ME).await
        else {
            panic!("gone");
        };
        assert!(gone(&error));
        assert!(read(&dir, "p-1").unwrap().remade_as.is_none());
        let _ = std::fs::remove_dir_all(dir);
    }

    /// A playlist listed nowhere here that can't be read keeps no copy and
    /// stays in the library.
    #[tokio::test]
    async fn an_unreadable_unlisted_playlist_is_not_taken_out() {
        let dir = temp_dir("unlisted-unread");
        let route = Fake::new(json_file(&dir, "p-1"), vec![read_answer(Err(status(500)))]);
        let response = recycle(
            &route,
            &dir,
            Recycle {
                listed: false,
                ..job("p-1", entry("p", 1))
            },
        )
        .await;
        assert!(matches!(response, ApiResponse::PlaylistNotRecycled { .. }));
        assert_eq!(route.requests().len(), 1, "no unfollow");
        assert!(read(&dir, "p-1").is_err());
        let _ = std::fs::remove_dir_all(dir);
    }
}
