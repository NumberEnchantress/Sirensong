//! Sirensong's recycling bin: a copy of each playlist deleted or taken out
//! of the library, kept on this computer so it can be put back.
//!
//! Each playlist is two files in the bin folder: `<id>.json` with what is
//! needed to put it back, and `<id>.jpg` with its cover when there was one.
//! The cover is written first, so a finished `.json` always has its cover.

use std::future::Future;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use serde::{Deserialize, Serialize};

use crate::api::ApiError;
use crate::api::models::{Playlist, PlaylistItem};
use crate::backend::{ApiRequest, ApiResponse};
use crate::folders::{Place, Row};
use crate::player::RootlistEntry;

/// How long a copy stays when the bin does not keep them forever.
pub const KEEP_DAYS: i64 = 90;
const DAY: i64 = 24 * 60 * 60;

/// One playlist in the bin, as kept on disk.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Entry {
    pub id: String,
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
    /// Whether `<id>.jpg` holds its cover.
    pub cover: bool,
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

fn json_file(dir: &Path, id: &str) -> PathBuf {
    dir.join(format!("{}.json", crate::paths::path_component(id)))
}

fn cover_file(dir: &Path, id: &str) -> PathBuf {
    dir.join(format!("{}.jpg", crate::paths::path_component(id)))
}

/// Keeps a copy, the cover first. Off the UI thread.
pub fn keep(dir: &Path, entry: &Entry, cover: Option<&[u8]>) -> std::io::Result<()> {
    if let Some(cover) = cover {
        fastframe_file::write(&cover_file(dir, &entry.id), cover)?;
    }
    let json = serde_json::to_vec_pretty(entry).map_err(std::io::Error::other)?;
    fastframe_file::write(&json_file(dir, &entry.id), &json)
}

/// The copy kept for a playlist.
pub fn read(dir: &Path, id: &str) -> std::io::Result<Entry> {
    let bytes = std::fs::read(json_file(dir, id))?;
    serde_json::from_slice(&bytes).map_err(std::io::Error::other)
}

/// The kept cover of a playlist, when it has one.
pub fn read_cover(dir: &Path, id: &str) -> Option<Vec<u8>> {
    std::fs::read(cover_file(dir, id)).ok()
}

/// Takes a copy out of the bin for good.
pub fn remove(dir: &Path, id: &str) -> std::io::Result<()> {
    for path in [json_file(dir, id), cover_file(dir, id)] {
        match std::fs::remove_file(path) {
            Err(error) if error.kind() != std::io::ErrorKind::NotFound => return Err(error),
            _ => {}
        }
    }
    Ok(())
}

/// Everything in the bin, newest first. With `prune`, copies older than the
/// bin keeps go first, and a cover left without its copy goes too.
pub fn list(dir: &Path, prune: bool, now: i64) -> Vec<Shown> {
    let Ok(files) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut entries = Vec::new();
    let mut covers = Vec::new();
    for file in files.flatten() {
        let path = file.path();
        match path.extension().and_then(|extension| extension.to_str()) {
            Some("json") => {
                let Some(entry) = std::fs::read(&path)
                    .ok()
                    .and_then(|bytes| serde_json::from_slice::<Entry>(&bytes).ok())
                else {
                    continue;
                };
                if prune && expired(entry.deleted_at, now) {
                    if let Err(error) = remove(dir, &entry.id) {
                        log::warn!("couldn't empty an old recycling bin entry: {error}");
                    }
                    continue;
                }
                entries.push(entry);
            }
            Some("jpg") => covers.push(path),
            _ => {}
        }
    }
    if prune {
        for cover in covers {
            if !cover.with_extension("json").exists() {
                let _ = std::fs::remove_file(cover);
            }
        }
    }
    entries.sort_by(|a, b| {
        b.deleted_at
            .cmp(&a.deleted_at)
            .then_with(|| a.name.cmp(&b.name))
    });
    entries
        .into_iter()
        .map(|entry| {
            let cover = entry
                .cover
                .then(|| read_cover(dir, &entry.id))
                .flatten()
                .map(|bytes| {
                    (
                        format!("bytes://recycle-bin/{}-{}.jpg", entry.id, entry.deleted_at),
                        Arc::from(bytes),
                    )
                });
            Shown {
                cover,
                ..Shown::of(&entry)
            }
        })
        .collect()
}

impl Shown {
    /// How a kept copy shows in the bin, before its cover is read.
    pub fn of(entry: &Entry) -> Self {
        Self {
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
    pub entry: Entry,
    pub snapshot_id: Option<String>,
    /// The playlist's own page file, when signed in.
    pub cache: Option<PathBuf>,
}

/// A playlist made again from its copy.
#[derive(Clone, Debug)]
pub struct Recreated {
    pub playlist: Playlist,
    /// The songs that could go in, which are all but files on a computer.
    pub songs: usize,
    pub added: usize,
    pub local: usize,
    pub error: Option<ApiError>,
}

/// Keeps a copy, then takes the playlist out of the library. Nothing is
/// taken out unless the copy was kept.
pub(crate) async fn recycle(route: &impl Route, dir: &Path, job: Recycle) -> ApiResponse {
    let Recycle {
        mut entry,
        snapshot_id,
        cache,
    } = job;
    let id = entry.id.clone();
    let kept = async {
        entry.songs = songs(route, cache, &id, snapshot_id.as_deref()).await?;
        entry.total = u32::try_from(entry.songs.len()).unwrap_or(u32::MAX);
        let cover = match entry.cover_url.as_deref() {
            Some(url) => route.cover(url).await,
            None => None,
        };
        entry.cover = cover.is_some();
        let dir = dir.to_path_buf();
        tokio::task::spawn_blocking(move || keep(&dir, &entry, cover.as_deref()))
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
    if let ApiResponse::PlaylistFollowChanged { result: Err(_), .. } = &response {
        // Still in the library, so not in the bin.
        let dir = dir.to_path_buf();
        let _ = tokio::task::spawn_blocking(move || remove(&dir, &id)).await;
    }
    response
}

/// The songs of a playlist in order: from its page file when that holds the
/// whole playlist as it is now, else read from Spotify.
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
    let mut songs = Vec::new();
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
                if read == 0 || (offset >= page.total && page.next.is_none()) {
                    return Ok(songs);
                }
            }
            ApiResponse::PlaylistItems {
                result: Err(error), ..
            } => return Err(error.to_string()),
            _ => return Err("the songs could not be read".into()),
        }
    }
    Ok(songs)
}

/// Follows a playlist again and checks Spotify still has it. Its copy
/// leaves the bin once it is back.
pub(crate) async fn restore(route: &impl Route, dir: &Path, id: String) -> ApiResponse {
    let followed = route
        .call(ApiRequest::FollowPlaylist {
            id: id.clone(),
            follow: true,
        })
        .await;
    let result = match followed {
        ApiResponse::PlaylistFollowChanged { result: Err(error), .. } => Err(error),
        _ => match route
            .call(ApiRequest::Playlist {
                id: id.clone(),
                generation: 0,
            })
            .await
        {
            ApiResponse::Playlist { result, .. } => result,
            _ => Err(ApiError::Decode("the playlist could not be read".into())),
        },
    };
    if result.is_ok() {
        let dir = dir.to_path_buf();
        let id = id.clone();
        let _ = tokio::task::spawn_blocking(move || remove(&dir, &id)).await;
    }
    ApiResponse::BinRestored { id, result }
}

/// Makes a new playlist from a copy: its name, description and privacy,
/// its songs in order but for files on a computer, and its cover. The copy
/// stays in the bin unless every song went in.
pub(crate) async fn recreate(route: &impl Route, dir: &Path, id: String) -> ApiResponse {
    let result = recreate_from(route, dir, &id).await;
    ApiResponse::BinRecreated { id, result }
}

async fn recreate_from(route: &impl Route, dir: &Path, id: &str) -> Result<Recreated, ApiError> {
    let entry = {
        let dir = dir.to_path_buf();
        let id = id.to_string();
        tokio::task::spawn_blocking(move || read(&dir, &id))
            .await
            .map_err(|error| ApiError::Decode(error.to_string()))?
            .map_err(|error| ApiError::Decode(error.to_string()))?
    };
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
    let uris: Vec<String> = entry
        .songs
        .iter()
        .filter(|song| !song.is_local)
        .map(|song| song.uri.clone())
        .collect();
    let local = entry.songs.len() - uris.len();
    let (added, error) = if uris.is_empty() {
        (0, None)
    } else {
        match route
            .call(ApiRequest::AddToPlaylist {
                playlist_id: playlist.id.clone(),
                playlist_name: entry.name.clone(),
                uris: uris.clone(),
                position: None,
                write: 0,
            })
            .await
        {
            ApiResponse::PlaylistItemsChanged { result: Ok(_), .. } => (uris.len(), None),
            ApiResponse::PlaylistItemsChanged {
                result: Err(error), ..
            } => (0, Some(error)),
            ApiResponse::PlaylistItemsPartly { done, error, .. } => (done, Some(error)),
            _ => (0, Some(ApiError::Decode("the songs could not be added".into()))),
        }
    };
    // A cover Spotify drew from the songs comes back by itself.
    let drawn = entry
        .cover_url
        .as_deref()
        .is_some_and(|url| url.contains("mosaic.scdn.co"));
    if entry.cover && !drawn {
        let file = {
            let dir = dir.to_path_buf();
            let id = id.to_string();
            tokio::task::spawn_blocking(move || {
                read_cover(&dir, &id).map(|bytes| crate::playlist_cover::prepare(&bytes))
            })
            .await
            .ok()
            .flatten()
        };
        match file {
            Some(Ok(cover)) => {
                if let ApiResponse::PlaylistCoverUploaded {
                    result: Err(error), ..
                } = route
                    .call(ApiRequest::UploadPlaylistCover {
                        id: playlist.id.clone(),
                        request: 0,
                        previous_urls: Vec::new(),
                        cover,
                    })
                    .await
                {
                    log::warn!("couldn't put the cover back on a restored playlist: {error}");
                }
            }
            Some(Err(error)) => log::warn!("couldn't read a kept cover: {error}"),
            None => {}
        }
    }
    if added == uris.len() {
        let dir = dir.to_path_buf();
        let id = id.to_string();
        let _ = tokio::task::spawn_blocking(move || remove(&dir, &id)).await;
    }
    Ok(Recreated {
        playlist,
        songs: uris.len(),
        added,
        local,
        error,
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

    fn entry(id: &str, deleted_at: i64) -> Entry {
        Entry {
            id: id.into(),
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

    /// The bin lists newest first, with song and local file counts and the
    /// kept cover.
    #[test]
    fn the_bin_lists_newest_first_with_covers() {
        let dir = temp_dir("list");
        let now = 1_000 * DAY;
        keep(&dir, &entry("old", now - 5 * DAY), None).unwrap();
        let mut new = entry("new", now - DAY);
        new.cover = true;
        keep(&dir, &new, Some(&[1, 2, 3])).unwrap();
        let shown = list(&dir, false, now);
        assert_eq!(
            shown.iter().map(|item| item.id.as_str()).collect::<Vec<_>>(),
            ["new", "old"]
        );
        assert_eq!((shown[0].songs, shown[0].local), (2, 1));
        assert_eq!(shown[0].cover.as_ref().unwrap().1.as_ref(), &[1, 2, 3]);
        assert!(shown[1].cover.is_none());
        assert_eq!(read(&dir, "old").unwrap(), entry("old", now - 5 * DAY));
        remove(&dir, "new").unwrap();
        assert!(read_cover(&dir, "new").is_none());
        let _ = std::fs::remove_dir_all(dir);
    }

    /// Copies older than 90 days go only when pruning; a cover left on its
    /// own goes with them.
    #[test]
    fn old_copies_go_only_when_pruning() {
        let dir = temp_dir("prune");
        let now = 1_000 * DAY;
        keep(&dir, &entry("old", now - 91 * DAY), Some(&[9])).unwrap();
        keep(&dir, &entry("recent", now - 89 * DAY), None).unwrap();
        fastframe_file::write(&dir.join("lost.jpg"), &[7]).unwrap();
        assert_eq!(list(&dir, false, now).len(), 2, "kept forever");
        let left = list(&dir, true, now);
        assert_eq!(
            left.iter().map(|item| item.id.as_str()).collect::<Vec<_>>(),
            ["recent"]
        );
        assert!(read(&dir, "old").is_err());
        assert!(read_cover(&dir, "old").is_none());
        assert!(!dir.join("lost.jpg").exists());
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
                        track: Some(crate::api::models::PlayableItem::Track(
                            crate::api::models::Track {
                                uri: (*uri).into(),
                                ..Default::default()
                            },
                        )),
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

    /// Without a page file the songs are read page by page; the copy and
    /// cover are on disk before the playlist is taken out.
    #[tokio::test]
    async fn the_copy_is_kept_before_the_playlist_is_taken_out() {
        let dir = temp_dir("recycle");
        let mut route = Fake::new(
            json_file(&dir, "p"),
            vec![
                page(&["spotify:track:1", "spotify:local:x:y:z:2"], 0, 3),
                page(&["spotify:track:3"], 2, 3),
                unfollowed(Ok(())),
            ],
        );
        route.cover = Some(Arc::from(vec![4u8, 5]));
        let mut kept = entry("p", 77);
        kept.songs.clear();
        kept.cover_url = Some("https://i.scdn.co/image/p".into());
        let response = recycle(
            &route,
            &dir,
            Recycle {
                entry: kept,
                snapshot_id: Some("s".into()),
                cache: None,
            },
        )
        .await;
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
        let entry = read(&dir, "p").unwrap();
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
        assert_eq!(read_cover(&dir, "p").unwrap(), [4, 5]);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// A copy that cannot be made leaves the playlist where it is; a
    /// removal Spotify refuses takes the copy back out of the bin.
    #[tokio::test]
    async fn no_copy_no_removal_and_a_refused_removal_leaves_no_copy() {
        let dir = temp_dir("refused");
        // A file where the bin folder should be: nothing can be written.
        let blocked = dir.join("blocked");
        fastframe_file::write(&blocked, b"x").unwrap();
        let route = Fake::new(json_file(&blocked, "p"), vec![page(&[], 0, 0)]);
        let response = recycle(
            &route,
            &blocked,
            Recycle {
                entry: entry("p", 1),
                snapshot_id: None,
                cache: None,
            },
        )
        .await;
        assert!(matches!(
            response,
            ApiResponse::PlaylistNotRecycled { ref id, .. } if id == "p"
        ));
        assert!(
            route
                .asked()
                .iter()
                .all(|(request, _)| !matches!(request, ApiRequest::FollowPlaylist { .. })),
            "not taken out"
        );

        let route = Fake::new(
            json_file(&dir, "p"),
            vec![
                page(&[], 0, 0),
                unfollowed(Err(ApiError::RateLimited)),
            ],
        );
        let response = recycle(
            &route,
            &dir,
            Recycle {
                entry: entry("p", 1),
                snapshot_id: None,
                cache: None,
            },
        )
        .await;
        assert!(matches!(
            response,
            ApiResponse::PlaylistFollowChanged { result: Err(_), .. }
        ));
        assert!(read(&dir, "p").is_err());
        let _ = std::fs::remove_dir_all(dir);
    }

    /// A page file holding the whole playlist as it is now gives the songs
    /// without asking Spotify; one for another version does not.
    #[tokio::test]
    async fn a_whole_page_file_of_the_same_version_gives_the_songs() {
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
        let route = Fake::new(json_file(&dir, "p"), vec![unfollowed(Ok(()))]);
        let job = |snapshot: &str| Recycle {
            entry: entry("p", 1),
            snapshot_id: Some(snapshot.into()),
            cache: Some(cache.clone()),
        };
        recycle(&route, &dir, job("s1")).await;
        assert_eq!(route.asked().len(), 1, "only the removal was sent");
        let kept = read(&dir, "p").unwrap();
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

        let route = Fake::new(
            json_file(&dir, "p"),
            vec![page(&["spotify:track:c"], 0, 1), unfollowed(Ok(()))],
        );
        recycle(&route, &dir, job("s2")).await;
        assert!(matches!(
            route.asked()[0].0,
            ApiRequest::PlaylistItems { offset: 0, .. }
        ));
        assert_eq!(read(&dir, "p").unwrap().songs.len(), 1);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// Put back: followed again and read; the copy leaves the bin. Gone:
    /// the copy stays for making it again.
    #[tokio::test]
    async fn restoring_follows_again_and_empties_the_entry() {
        let dir = temp_dir("restore");
        keep(&dir, &entry("p", 1), None).unwrap();
        let back = Playlist {
            id: "p".into(),
            ..Playlist::default()
        };
        let route = Fake::new(
            json_file(&dir, "p"),
            vec![
                ApiResponse::PlaylistFollowChanged {
                    id: "p".into(),
                    followed: true,
                    result: Ok(()),
                },
                ApiResponse::Playlist {
                    id: "p".into(),
                    generation: 0,
                    result: Ok(back),
                },
            ],
        );
        let response = restore(&route, &dir, "p".into()).await;
        assert!(matches!(response, ApiResponse::BinRestored { result: Ok(_), .. }));
        assert!(matches!(
            route.asked()[0].0,
            ApiRequest::FollowPlaylist { follow: true, .. }
        ));
        assert!(read(&dir, "p").is_err());

        keep(&dir, &entry("p", 1), None).unwrap();
        let gone = || ApiError::Status {
            status: 404,
            message: "Not found".into(),
        };
        let route = Fake::new(
            json_file(&dir, "p"),
            vec![ApiResponse::PlaylistFollowChanged {
                id: "p".into(),
                followed: true,
                result: Err(gone()),
            }],
        );
        let response = restore(&route, &dir, "p".into()).await;
        assert!(matches!(response, ApiResponse::BinRestored { result: Err(_), .. }));
        assert!(read(&dir, "p").is_ok());
        let _ = std::fs::remove_dir_all(dir);
    }

    /// Made again: its name, privacy and plain description, then its songs
    /// in order without local files. A partial add keeps the copy.
    #[tokio::test]
    async fn recreating_adds_the_songs_in_order_without_local_files() {
        let dir = temp_dir("recreate");
        let mut kept = entry("p", 1);
        kept.public = Some(true);
        kept.description = "Mixed <a href=\"spotify:user:x\">by me</a>".into();
        kept.songs.push(Song {
            uri: "spotify:track:two".into(),
            ..Song::default()
        });
        keep(&dir, &kept, None).unwrap();
        let made = Playlist {
            id: "n".into(),
            uri: "spotify:playlist:n".into(),
            ..Playlist::default()
        };
        let answers = |add: ApiResponse| {
            vec![ApiResponse::PlaylistCreated(Ok(made.clone())), add]
        };
        let route = Fake::new(
            json_file(&dir, "p"),
            answers(ApiResponse::PlaylistItemsPartly {
                id: "n".into(),
                write: 0,
                message: String::new(),
                done: 1,
                snapshot: None,
                error: ApiError::RateLimited,
            }),
        );
        let response = recreate(&route, &dir, "p".into()).await;
        let ApiResponse::BinRecreated {
            result: Ok(recreated),
            ..
        } = response
        else {
            panic!("made again");
        };
        assert_eq!(
            (recreated.songs, recreated.added, recreated.local),
            (2, 1, 1)
        );
        let asked = route.asked();
        assert!(matches!(
            &asked[0].0,
            ApiRequest::CreatePlaylist { name, public: true, description }
                if name == "Playlist p" && description == "Mixed by me"
        ));
        assert!(matches!(
            &asked[1].0,
            ApiRequest::AddToPlaylist { playlist_id, uris, .. }
                if playlist_id == "n" && uris == &["spotify:track:one", "spotify:track:two"]
        ));
        assert!(read(&dir, "p").is_ok(), "kept while songs are missing");

        let route = Fake::new(
            json_file(&dir, "p"),
            answers(ApiResponse::PlaylistItemsChanged {
                id: "n".into(),
                write: 0,
                message: String::new(),
                result: Ok(None),
            }),
        );
        recreate(&route, &dir, "p".into()).await;
        assert!(read(&dir, "p").is_err(), "emptied once whole");
        let _ = std::fs::remove_dir_all(dir);
    }
}
