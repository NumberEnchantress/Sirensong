//! UI state, loaded data, and pending actions.

use std::collections::HashMap;
use std::sync::Arc;
use std::time::Instant;

use crate::api::models::*;

/// One table row: the playable, when it was added, who added it.
pub type TableItem = (PlayableItem, Option<String>, Option<String>);

/// Cached track-table rows for one page.
///
/// Lives on the app, not in egui temp data, so it dies with page eviction,
/// sign-out, and `reset_data`. A generation token stops a recreated page
/// from reusing a stale copy that still has the old revision number.
pub struct TableRowsCache {
    pub generation: u64,
    pub items_revision: u64,
    pub user_names_revision: u64,
    pub items: Arc<Vec<TableItem>>,
    /// Playlist rows retain their server slots, including gaps for unavailable items.
    pub playlist_positions: Option<Arc<Vec<usize>>>,
    pub playlist_raw_count: usize,
    pub playlist_duration_ms: u64,
    pub playlist_owner: Option<(Option<String>, String)>,
    /// Set only when the next revision extends this cached playlist prefix.
    pub playlist_append_revision: Option<u64>,
}

impl TableRowsCache {
    /// Retained heap for this cache: nested track/episode metadata, not just
    /// the top-level URI and title.
    pub fn retained_bytes(&self) -> usize {
        std::mem::size_of::<Self>()
            + self.items.capacity() * std::mem::size_of::<TableItem>()
            + self.playlist_positions.as_ref().map_or(0, |positions| {
                positions.capacity() * std::mem::size_of::<usize>()
            })
            + self.playlist_owner.as_ref().map_or(0, |(id, name)| {
                id.as_ref().map_or(0, String::len) + name.len()
            })
            + self
                .items
                .iter()
                .map(|(item, added, by)| {
                    playable_retained_bytes(item)
                        + added.as_ref().map(String::len).unwrap_or(0)
                        + by.as_ref().map(String::len).unwrap_or(0)
                })
                .sum::<usize>()
    }
}

fn playable_retained_bytes(item: &PlayableItem) -> usize {
    match item {
        PlayableItem::Track(track) => track_retained_bytes(track),
        PlayableItem::Episode(episode) => episode_retained_bytes(episode),
    }
}

fn artist_ref_retained_bytes(artist: &ArtistRef) -> usize {
    artist.name.len()
        + artist.id.as_ref().map(String::len).unwrap_or(0)
        + artist.uri.as_ref().map(String::len).unwrap_or(0)
}

fn image_retained_bytes(images: &[Image]) -> usize {
    images.iter().map(|image| image.url.len()).sum()
}

fn album_retained_bytes(album: &Album) -> usize {
    album.id.len()
        + album.name.len()
        + album.uri.len()
        + album.album_type.as_ref().map(String::len).unwrap_or(0)
        + album.release_date.as_ref().map(String::len).unwrap_or(0)
        + image_retained_bytes(&album.images)
        + album
            .artists
            .iter()
            .map(artist_ref_retained_bytes)
            .sum::<usize>()
}

fn track_retained_bytes(track: &Track) -> usize {
    std::mem::size_of::<Track>()
        + track.name.len()
        + track.uri.len()
        + track.id.as_ref().map(String::len).unwrap_or(0)
        + track
            .artists
            .iter()
            .map(artist_ref_retained_bytes)
            .sum::<usize>()
        + track.album.as_ref().map(album_retained_bytes).unwrap_or(0)
}

fn episode_retained_bytes(episode: &Episode) -> usize {
    std::mem::size_of::<Episode>()
        + episode.id.len()
        + episode.name.len()
        + episode.uri.len()
        + episode.description.len()
        + image_retained_bytes(&episode.images)
}

/// Every screen the central panel can show.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Page {
    Home,
    /// The Library as its own pane shows it, in the middle instead.
    Library,
    TopSongs,
    /// The songs in the local files folders and the songs added here.
    LocalFiles,
    /// The songs of the latest releases from followed artists.
    NewReleases,
    Search,
    LikedSongs,
    Albums,
    Artists,
    Podcasts,
    Episodes,
    Playlist(String),
    Album(String),
    Artist(String),
    Show(String),
    /// Spotify's radio seeded by a song, playlist, album, or artist, by the
    /// seed's URI.
    Radio(String),
    Queue,
    Settings,
    /// The guessing game.
    Game,
}

impl Page {
    pub fn encode(&self) -> String {
        match self {
            Page::Home => "home".into(),
            Page::Library => "library".into(),
            Page::TopSongs => "top-songs".into(),
            Page::LocalFiles => "local-files".into(),
            Page::NewReleases => "new-releases".into(),
            Page::Search => "search".into(),
            Page::LikedSongs => "liked".into(),
            Page::Albums => "albums".into(),
            Page::Artists => "artists".into(),
            Page::Podcasts => "podcasts".into(),
            Page::Episodes => "episodes".into(),
            Page::Playlist(id) => format!("playlist:{id}"),
            Page::Album(id) => format!("album:{id}"),
            Page::Artist(id) => format!("artist:{id}"),
            Page::Show(id) => format!("show:{id}"),
            Page::Radio(seed) => format!("radio:{seed}"),
            Page::Queue => "queue".into(),
            Page::Settings => "settings".into(),
            Page::Game => "game".into(),
        }
    }

    pub fn decode(text: &str) -> Option<Self> {
        Some(match text {
            "home" => Page::Home,
            "library" => Page::Library,
            "top-songs" => Page::TopSongs,
            "local-files" => Page::LocalFiles,
            "new-releases" => Page::NewReleases,
            "search" => Page::Search,
            "liked" => Page::LikedSongs,
            "albums" => Page::Albums,
            "artists" => Page::Artists,
            "podcasts" => Page::Podcasts,
            "episodes" => Page::Episodes,
            "queue" => Page::Queue,
            "settings" => Page::Settings,
            "game" => Page::Game,
            other => {
                let (kind, id) = other.split_once(':')?;
                match kind {
                    "playlist" => Page::Playlist(id.into()),
                    "album" => Page::Album(id.into()),
                    "artist" => Page::Artist(id.into()),
                    "show" => Page::Show(id.into()),
                    "radio" if crate::util::station_uri(id).is_some() => Page::Radio(id.into()),
                    _ => return None,
                }
            }
        })
    }

    /// Opens whatever a Spotify URI points at.
    /// Whether pane 2 can hold this page in place of the Library: any page
    /// but the Library, which is in one pane at a time.
    pub fn fits_library_pane(&self) -> bool {
        *self != Page::Library
    }

    /// Whether a click on this page's link in the Library opens it beside
    /// the Library rather than in its place: what the Library lists, not
    /// the app's own places, which take the Library's pane.
    pub fn opens_beside_the_library(&self) -> bool {
        !matches!(
            self,
            Page::Home | Page::Library | Page::Search | Page::Queue | Page::Settings | Page::Game
        )
    }

    pub fn from_uri(uri: &str) -> Option<Self> {
        let mut parts = uri.split(':');
        let _ = parts.next()?;
        let kind = parts.next()?;
        let id = parts.next()?.to_string();
        Some(match kind {
            "playlist" => Page::Playlist(id),
            "album" => Page::Album(id),
            "artist" => Page::Artist(id),
            "show" => Page::Show(id),
            _ => return None,
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum QueueTab {
    #[default]
    Queue,
    Recents,
    /// Both at once: the playing song in the middle, what comes next on
    /// one side and what played on the other.
    Both,
}

impl QueueTab {
    pub fn encode(self) -> &'static str {
        match self {
            Self::Queue => "queue",
            Self::Recents => "recents",
            Self::Both => "both",
        }
    }

    pub fn decode(text: &str) -> Option<Self> {
        match text {
            "queue" => Some(Self::Queue),
            "recents" => Some(Self::Recents),
            "both" => Some(Self::Both),
            // Backward compatibility with the old tab name.
            "recently_played" => Some(Self::Recents),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub enum Loadable<T> {
    #[default]
    NotLoaded,
    Loading,
    Loaded(T),
    Failed(String),
}

impl<T> Loadable<T> {
    pub fn get(&self) -> Option<&T> {
        match self {
            Loadable::Loaded(value) => Some(value),
            _ => None,
        }
    }

    pub fn get_mut(&mut self) -> Option<&mut T> {
        match self {
            Loadable::Loaded(value) => Some(value),
            _ => None,
        }
    }

    pub fn is_loading(&self) -> bool {
        matches!(self, Loadable::Loading)
    }

    pub fn needs_load(&self) -> bool {
        matches!(self, Loadable::NotLoaded | Loadable::Failed(_))
    }

    pub fn from_result<E: std::fmt::Display>(result: Result<T, E>) -> Self {
        match result {
            Ok(value) => Loadable::Loaded(value),
            Err(error) => Loadable::Failed(error.to_string()),
        }
    }

    /// Keeps an already loaded value when a refresh fails.
    pub fn refresh<E: std::fmt::Display>(&mut self, result: Result<T, E>) {
        if result.is_ok() || self.get().is_none() {
            *self = Self::from_result(result);
        }
    }
}

/// An offset-paginated list that loads on demand as the user scrolls.
#[derive(Clone, Debug)]
pub struct PagedList<T> {
    pub items: Vec<T>,
    /// Spotify offset of the first item. Nonzero for a directly opened page.
    pub base_offset: u32,
    pub windows: std::collections::BTreeMap<u32, Vec<T>>,
    pub window_request: Option<u32>,
    pub total: Option<u32>,
    pub next_offset: Option<u32>,
    pub loading: bool,
    pub error: Option<String>,
    pub loaded_once: bool,
    pub revision: u64,
}

impl<T: Clone> PagedList<T> {
    /// Every row from the top to the total, joined from the rows shown and
    /// the windows put aside, once they hold them all.
    pub fn whole_rows(&self) -> Option<Vec<T>> {
        if self.first_gap().is_some() {
            return None;
        }
        let total = self.total? as usize;
        let mut rows = Vec::with_capacity(total);
        let mut spans: Vec<(u32, &Vec<T>)> =
            self.windows.iter().map(|(start, items)| (*start, items)).collect();
        spans.push((self.base_offset, &self.items));
        spans.sort_by_key(|(start, _)| *start);
        for (start, items) in spans {
            let skip = rows.len().saturating_sub(start as usize);
            rows.extend(items.iter().skip(skip).cloned());
        }
        rows.truncate(total);
        (rows.len() == total).then_some(rows)
    }
}

impl<T> Default for PagedList<T> {
    fn default() -> Self {
        Self {
            items: Vec::new(),
            base_offset: 0,
            windows: Default::default(),
            window_request: None,
            total: None,
            next_offset: Some(0),
            loading: false,
            error: None,
            loaded_once: false,
            revision: 0,
        }
    }
}

impl<T> PagedList<T> {
    /// Select a cached window, or reserve a direct request for the visible row.
    /// Adjacent windows merge on arrival, so a viewport can cross page edges.
    pub fn window_at(&mut self, position: u32, size: u32) -> Option<u32> {
        if self.loading
            || self.error.is_some()
            || size == 0
            || self.total.is_none_or(|total| position >= total)
            || (self.base_offset..self.base_offset.saturating_add(self.items.len() as u32))
                .contains(&position)
        {
            return None;
        }
        let cached = self
            .windows
            .range(..=position)
            .next_back()
            .filter(|(start, items)| position < start.saturating_add(items.len() as u32))
            .map(|(start, _)| *start);
        if let Some(start) = cached {
            self.save_window();
            self.items = self.windows.remove(&start).unwrap();
            self.base_offset = start;
            self.loaded_once = true;
            self.join_windows();
            self.revision = self.revision.wrapping_add(1);
            return None;
        }
        let offset = position / size * size;
        let end = self.base_offset.saturating_add(self.items.len() as u32);
        // Adjacent reads extend the visible window; only a distant jump swaps it.
        if offset > end || offset.saturating_add(size) < self.base_offset {
            self.save_window();
            self.base_offset = offset;
            self.loaded_once = false;
            self.next_offset = Some(offset);
            self.revision = self.revision.wrapping_add(1);
        }
        self.window_request = Some(offset);
        self.loading = true;
        Some(offset)
    }

    fn save_window(&mut self) {
        if !self.items.is_empty() {
            self.windows
                .insert(self.base_offset, std::mem::take(&mut self.items));
        }
    }

    /// Edits or refreshes invalidate other windows' server positions.
    pub fn clear_windows(&mut self) {
        self.windows.clear();
        self.window_request = None;
    }

    fn join_windows(&mut self) {
        // The incoming page wins overlaps; retain cached rows on either side.
        loop {
            let end = self.base_offset.saturating_add(self.items.len() as u32);
            let adjacent = self
                .windows
                .iter()
                .find(|(start, items)| {
                    **start <= end && start.saturating_add(items.len() as u32) >= self.base_offset
                })
                .map(|(start, _)| *start);
            let Some(start) = adjacent else {
                break;
            };
            let mut other = self.windows.remove(&start).unwrap();
            let other_end = start.saturating_add(other.len() as u32);
            if start < self.base_offset {
                let tail = if other_end > end {
                    other.split_off((end - start) as usize)
                } else {
                    Vec::new()
                };
                other.truncate((self.base_offset - start) as usize);
                other.append(&mut self.items);
                other.extend(tail);
                self.items = other;
                self.base_offset = start;
            } else if other_end > end {
                self.items
                    .extend(other.into_iter().skip((end - start) as usize));
            }
        }
        self.next_offset = Some(self.base_offset.saturating_add(self.items.len() as u32))
            .filter(|end| self.total.is_some_and(|total| *end < total));
    }

    pub fn reset(&mut self) {
        *self = Self {
            revision: self.revision.wrapping_add(1),
            ..Default::default()
        };
    }

    pub fn can_load_more(&self) -> bool {
        !self.loading && (self.window_request.is_some() || self.next_offset.is_some())
    }

    /// The first row, from the top, that neither the rows shown nor a
    /// window put aside hold: where reading the rest of a windowed list
    /// goes on. `None` once every row up to the total is held.
    pub fn first_gap(&self) -> Option<u32> {
        let total = self.total?;
        let mut spans: Vec<(u32, u32)> = self
            .windows
            .iter()
            .map(|(start, items)| (*start, start.saturating_add(items.len() as u32)))
            .collect();
        spans.push((
            self.base_offset,
            self.base_offset.saturating_add(self.items.len() as u32),
        ));
        spans.sort_unstable();
        let mut held = 0;
        for (start, end) in spans {
            if start > held {
                break;
            }
            held = held.max(end);
        }
        (held < total).then_some(held)
    }

    /// Keeps rows read from `offset` aside, as a window, without touching
    /// the rows shown: rows already held win, and windows that meet join.
    pub fn absorb_aside(&mut self, offset: u32, mut items: Vec<T>) {
        let shown = (
            self.base_offset,
            self.base_offset.saturating_add(self.items.len() as u32),
        );
        // Only the part of the read before the next rows held is new.
        let next_held = self
            .windows
            .range(offset.saturating_add(1)..)
            .next()
            .map(|(start, _)| *start)
            .into_iter()
            .chain((shown.0 > offset).then_some(shown.0))
            .min();
        if let Some(next) = next_held {
            items.truncate(next.saturating_sub(offset) as usize);
        }
        if items.is_empty() || (shown.0..shown.1).contains(&offset) {
            return;
        }
        match self
            .windows
            .range_mut(..offset)
            .next_back()
            .filter(|(start, window)| start.saturating_add(window.len() as u32) >= offset)
        {
            Some((start, window)) => {
                window.truncate(offset.saturating_sub(*start) as usize);
                window.extend(items);
            }
            None => {
                if let Some(existing) = self.windows.get(&offset)
                    && existing.len() >= items.len()
                {
                    return;
                }
                self.windows.insert(offset, items);
            }
        }
        // A window that now reaches the next one takes it in.
        loop {
            let mut starts = self.windows.keys().copied();
            let joined = starts.next().and_then(|mut previous| {
                starts.find_map(|start| {
                    let reach = previous.saturating_add(self.windows[&previous].len() as u32);
                    let found = (reach >= start).then_some((previous, start));
                    previous = start;
                    found
                })
            });
            let Some((into, from)) = joined else {
                break;
            };
            let later = self.windows.remove(&from).unwrap();
            let window = self.windows.get_mut(&into).unwrap();
            let end = into.saturating_add(window.len() as u32);
            window.extend(later.into_iter().skip(end.saturating_sub(from) as usize));
        }
    }

    pub fn is_complete(&self) -> bool {
        self.loaded_once && self.base_offset == 0 && self.next_offset.is_none()
    }

    pub fn absorb(&mut self, offset: u32, page: Page_<T>) {
        let window = self.window_request.take().is_some();
        let next_offset = page.next_offset();
        if window {
            if self.total.is_some_and(|total| total != page.total) {
                self.clear_windows();
                self.items.clear();
            } else {
                self.save_window();
            }
            self.base_offset = offset;
            self.items = page.items;
        } else {
            if offset == 0 {
                self.clear_windows();
                self.items.clear();
                self.base_offset = 0;
            } else if !self.loaded_once {
                self.items.clear();
                self.base_offset = offset;
            }
            let relative = offset.saturating_sub(self.base_offset) as usize;
            if relative < self.items.len() {
                self.items.truncate(relative);
            }
            self.items.extend(page.items);
        }
        self.total = Some(page.total);
        self.next_offset = next_offset;
        if window || !self.windows.is_empty() {
            self.join_windows();
        }
        self.loading = false;
        self.error = None;
        self.loaded_once = true;
        self.revision = self.revision.wrapping_add(1);
    }

    pub fn retain<F>(&mut self, f: F)
    where
        F: FnMut(&T) -> bool,
    {
        self.items.retain(f);
        self.revision = self.revision.wrapping_add(1);
    }

    pub fn reorder(&mut self, from: usize, to: usize) {
        if from < self.items.len() && to <= self.items.len() {
            let item = self.items.remove(from);
            let insert_at = if to > from { to - 1 } else { to };
            self.items.insert(insert_at.min(self.items.len()), item);
            self.revision = self.revision.wrapping_add(1);
        }
    }

    /// Adopt a disk prefix without replacing a distant viewport or its request.
    pub fn adopt_cached_prefix(&mut self, items: Vec<T>, total: u32, next_offset: Option<u32>) {
        if self.base_offset == 0 && self.window_request.is_none() {
            self.restore_cached(items, total, next_offset);
        } else {
            if self.base_offset == 0 {
                self.items = items;
                self.next_offset = next_offset;
                self.loaded_once = true;
            } else {
                self.windows.insert(0, items);
            }
            self.total = Some(total);
            self.revision = self.revision.wrapping_add(1);
        }
    }

    pub fn restore_cached(&mut self, items: Vec<T>, total: u32, next_offset: Option<u32>) {
        self.clear_windows();
        self.items = items;
        self.base_offset = 0;
        self.total = Some(total);
        self.next_offset = next_offset;
        self.loading = false;
        self.loaded_once = true;
        self.error = None;
        self.revision = self.revision.wrapping_add(1);
    }

    pub fn fail(&mut self, error: String) {
        self.loading = false;
        self.error = Some(error);
        self.loaded_once = true;
    }

    pub fn reset_at(&mut self, offset: u32) {
        self.reset();
        self.base_offset = offset;
        self.next_offset = Some(offset);
    }
}

type Page_<T> = crate::api::models::Page<T>;

/// Selected track-table rows for batch actions.
///
/// Selection belongs to one page and clears when sorting, filtering, or paging
/// changes the row order.
#[derive(Clone, Debug, Default)]
pub struct RowSelection {
    pub rows: std::collections::BTreeSet<usize>,
    /// Row used as the anchor for shift-click ranges.
    pub anchor: Option<usize>,
}

/// Selection behavior for a row click.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RowPick {
    /// Select only this row.
    Only,
    /// Toggle this row.
    Toggle,
    /// Everything from the anchor to here.
    Range,
}

/// A cursor-paginated list (followed artists).
#[derive(Clone, Debug)]
pub struct CursorList<T> {
    pub items: Vec<T>,
    pub after: Option<String>,
    pub loading: bool,
    pub error: Option<String>,
    pub loaded_once: bool,
    pub complete: bool,
}

impl<T> Default for CursorList<T> {
    fn default() -> Self {
        Self {
            items: Vec::new(),
            after: None,
            loading: false,
            error: None,
            loaded_once: false,
            complete: false,
        }
    }
}

impl<T> CursorList<T> {
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    pub fn can_load_more(&self) -> bool {
        !self.loading && !self.complete
    }
}

#[derive(Default)]
pub struct Library {
    pub playlists: Loadable<Vec<Playlist>>,
    pub playlists_next: Option<u32>,
    /// Which load of the playlists the pages on their way belong to. Every
    /// load from the top takes a new one, so a page asked for by an earlier
    /// load is not taken into the new list, even at the same offset.
    pub playlists_generation: u64,
    /// The later playlist page on its way, so a second answer for a page
    /// already taken adds nothing.
    pub playlists_asked: Option<u32>,
    /// When the load on its way began, or `None` when none is.
    pub playlists_loading_since: Option<Instant>,
    /// The pages of a reload while the previous list stays shown. The new
    /// list replaces it whole once its last page arrives, so the sidebar
    /// never shrinks to the first page and grows back.
    pub playlists_incoming: Option<Vec<Playlist>>,
    /// Playlists created or removed here, held over loads that may not
    /// show the change yet.
    pub playlists_edits: Vec<PlaylistEdit>,
    /// When a load that Spotify turned away is asked for again.
    pub playlists_retry_at: Option<Instant>,
    /// The list shown is whole: every page of one load, or a restored
    /// cache. Only a whole list is saved for the next start.
    pub playlists_whole: bool,
    pub liked: PagedList<SavedTrack>,
    pub albums: PagedList<SavedAlbum>,
    pub artists: CursorList<Artist>,
    pub shows: PagedList<SavedShow>,
    pub episodes: PagedList<SavedEpisode>,
    pub filter: String,
}

/// A playlist created or removed here, shown that way whatever a load that
/// began before Spotify confirmed it says.
#[derive(Clone, Debug)]
pub struct PlaylistEdit {
    pub uri: String,
    /// The playlist to list, or `None` when it was removed.
    pub added: Option<Playlist>,
    /// The first load that can tell of the change: one asked for after
    /// Spotify confirmed it. `None` while it is unconfirmed.
    pub settled_by: Option<u64>,
}

/// Time range for top tracks affinity rankings.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum TopPeriod {
    #[default]
    ShortTerm,
    MediumTerm,
    LongTerm,
}

impl TopPeriod {
    pub const ALL: [TopPeriod; 3] = [Self::ShortTerm, Self::MediumTerm, Self::LongTerm];

    pub fn as_spotify(self) -> &'static str {
        match self {
            Self::ShortTerm => "short_term",
            Self::MediumTerm => "medium_term",
            Self::LongTerm => "long_term",
        }
    }

    pub fn index(self) -> usize {
        match self {
            Self::ShortTerm => 0,
            Self::MediumTerm => 1,
            Self::LongTerm => 2,
        }
    }

    pub fn from_index(index: usize) -> Self {
        match index {
            1 => Self::MediumTerm,
            2 => Self::LongTerm,
            _ => Self::ShortTerm,
        }
    }

    pub fn label(self, locale: crate::i18n::Locale) -> std::borrow::Cow<'static, str> {
        use crate::i18n::gettext;
        match self {
            Self::ShortTerm => gettext(locale, "Last 4 weeks"),
            Self::MediumTerm => gettext(locale, "Last 6 months"),
            Self::LongTerm => gettext(locale, "Past year"),
        }
    }

    pub fn subtitle(self, locale: crate::i18n::Locale) -> std::borrow::Cow<'static, str> {
        use crate::i18n::gettext;
        match self {
            Self::ShortTerm => gettext(
                locale,
                "Calculated from your listening over approximately the last 4 weeks.",
            ),
            Self::MediumTerm => gettext(
                locale,
                "Calculated from your listening over approximately the last 6 months.",
            ),
            Self::LongTerm => gettext(
                locale,
                "Calculated from several years of listening history.",
            ),
        }
    }
}

#[derive(Default)]
pub struct HomeData {
    pub recently_played: Loadable<Vec<PlayHistory>>,
    pub top_artists: Loadable<Vec<Artist>>,
    /// Active period selected for top songs.
    pub top_period: TopPeriod,
    /// Whether the user has chosen a period during this session, preventing
    /// late cache restoration from overriding their selection.
    pub top_period_selected: bool,
    /// The 20-track preview shown on Home for the active period.
    pub top_tracks: Loadable<Vec<Track>>,
    /// Cached 20-track previews for each period.
    pub top_tracks_by_period: [Loadable<Vec<Track>>; 3],
    /// Generations for each period's Home top tracks requests.
    pub top_tracks_generations: [u64; 3],
    /// The separately loaded, complete ranking shown by the Top Songs page for the active period.
    pub top_songs: Loadable<Vec<Track>>,
    /// Cached complete rankings for each period.
    pub top_songs_by_period: [Loadable<Vec<Track>>; 3],
    pub top_songs_loading: bool,
    pub top_songs_complete: bool,
    pub top_songs_by_period_loading: [bool; 3],
    pub top_songs_by_period_complete: [bool; 3],
    pub recommendations: Loadable<Vec<Track>>,
    pub made_for_you: Loadable<Vec<Playlist>>,
    /// Whether the displayed cards came from the personalized session route.
    pub made_for_you_personalized: bool,
    /// Independent request serial: playback readiness can supersede a fallback.
    pub made_for_you_generation: u64,
    /// One outstanding shelf answer counts toward the Home refresh.
    pub made_for_you_loading: bool,
    /// Whether playback was ready when the current shelf request began.
    pub made_for_you_session_requested: bool,
    pub top_mixes: Loadable<Vec<Playlist>>,
    /// The latest releases from followed artists, newest first.
    pub new_releases: Loadable<Vec<Album>>,
    pub new_releases_generation: u64,
    /// One outstanding New releases answer counts toward the Home refresh.
    pub new_releases_loading: bool,
    /// The songs of `new_releases`, for the New releases page, and the
    /// releases they were read for.
    pub new_release_tracks: Loadable<Vec<Track>>,
    pub new_release_tracks_for: Vec<String>,
    pub new_release_tracks_generation: u64,
    /// Saved podcasts with their newest episodes, in library order, for the
    /// podcast shelf. A refresh replaces them only once it answers.
    pub podcasts: Vec<(Show, Vec<Episode>)>,
    /// The Home generation whose podcast episodes were last asked for.
    pub podcasts_generation: u64,
    pub generation: u64,
    pub top_songs_generation: u64,
    pub top_songs_generations: [u64; 3],
    pub requested: bool,
    pub loaded_at: Option<Instant>,
    /// Answers the current refresh still waits for.
    pub awaiting: usize,
    /// An answer of the current refresh failed, so the shelves may show
    /// older, cached rows: the network coming back reads them again.
    pub refresh_failed: bool,
    /// Spotify answered for the podcasts, or there are none to ask about,
    /// so a late cache does not bring back what it showed before.
    pub podcasts_answered: bool,
}

/// What the top bar's spinner says the app is waiting for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BackgroundActivity {
    /// The playlist list or Home is being read again behind what it shows.
    Library,
    /// A check for a newer release.
    Updates,
    /// Any other request to Spotify.
    Spotify,
}

/// What Home last showed for one account, shown at the next start while
/// Home is read again.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct HomeSnapshot {
    /// `None` for a shelf Spotify had not answered for, so it loads again
    /// at the next start instead of showing as empty.
    pub recently_played: Option<Vec<PlayHistory>>,
    pub top_artists: Option<Vec<Artist>>,
    /// Last 4 weeks top tracks preview (retained for backward compatibility).
    pub top_tracks: Option<Vec<Track>>,
    /// Last 6 months top tracks preview.
    pub top_tracks_medium: Option<Vec<Track>>,
    /// Past year top tracks preview.
    pub top_tracks_long: Option<Vec<Track>>,
    /// Active period selected for top songs.
    pub top_period: TopPeriod,
    /// The ordered shelf and its origin, retained across restarts.
    pub made_for_you: Option<Vec<Playlist>>,
    pub made_for_you_personalized: bool,
    pub top_mixes: Option<Vec<Playlist>>,
    pub new_releases: Option<Vec<Album>>,
    /// Legacy search shelves, read for compatibility with older cache files.
    #[serde(skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub discover: std::collections::BTreeMap<String, Vec<Playlist>>,
    pub podcasts: Vec<(Show, Vec<Episode>)>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SearchFilter {
    #[default]
    All,
    Songs,
    Artists,
    Albums,
    Playlists,
    Podcasts,
    Episodes,
}

impl SearchFilter {
    pub const ALL: [SearchFilter; 7] = [
        Self::All,
        Self::Songs,
        Self::Artists,
        Self::Albums,
        Self::Playlists,
        Self::Podcasts,
        Self::Episodes,
    ];

    pub fn label(self, locale: crate::i18n::Locale) -> std::borrow::Cow<'static, str> {
        use crate::i18n::{gettext, pgettext};
        match self {
            Self::All => pgettext(locale, "filter", "All"),
            Self::Songs => gettext(locale, "Songs"),
            Self::Artists => gettext(locale, "Artists"),
            Self::Albums => gettext(locale, "Albums"),
            Self::Playlists => gettext(locale, "Playlists"),
            Self::Podcasts => gettext(locale, "Podcasts"),
            Self::Episodes => gettext(locale, "Episodes"),
        }
    }
}

#[derive(Default)]
pub struct SearchState {
    pub query: String,
    pub committed: String,
    /// The search as typed, before Vacuum turned stand-ins into what they
    /// stand for; the same as `committed` when it is off.
    pub typed: String,
    pub serial: u64,
    pub results: Loadable<SearchResults>,
    pub results_serial: u64,
    pub playlists: Option<(u64, crate::api::models::Page<Playlist>)>,
    pub catalogue_pending: bool,
    pub playlists_pending: bool,
    pub error: Option<String>,
    pub filter: SearchFilter,
    pub typed_at: Option<Instant>,
    /// Counts runs of typing in the search field. A run ends when the field
    /// is emptied, its selected text is typed over, or the query is
    /// submitted.
    pub edit_run: u64,
    /// The run the committed query came from, and whether it is still being
    /// typed. None for a recent search or a link.
    pub committed_run: Option<(u64, bool)>,
    /// The Recent searches entry a run recorded. A pause while typing commits
    /// a prefix; the next query of the same run replaces it.
    pub typed_entry: Option<(u64, String)>,
    pub focus_requested: bool,
}

#[derive(Default)]
pub struct PlaylistPage {
    pub generation: u64,
    /// Generation that produced the rows, which may lag during refresh.
    pub items_generation: u64,
    pub playlist: Loadable<Playlist>,
    pub items: PagedList<PlaylistItem>,
    pub filter: String,
    /// Contributor IDs from loaded pages and a sample of the final page.
    pub contributors: std::collections::BTreeSet<String>,
    /// Whether contributors were sampled from the final page.
    pub tail_checked: bool,
    /// Whether this generation's disk cache read has finished.
    pub cache_checked: bool,
    /// The generation whose disk cache read was asked for. Pages are made
    /// sure of on every frame, so one read per generation keeps a page whose
    /// songs never arrive from reading the disk, and logging, each frame.
    pub cache_requested: Option<u64>,
    /// The Spotify offset through which this snapshot is saved on disk.
    pub cache_saved_through: Option<u32>,
    pub cache_saved_total: Option<u32>,
    /// Number of rows in that checkpoint. Spotify offsets may skip positions.
    pub cache_saved_rows: usize,
    /// Identifies an in-flight checkpoint across generation resets until it completes.
    /// One checkpoint at a time lets failed appends be retried safely.
    pub cache_write_pending: Option<PlaylistCachePending>,
    /// False when existing rows may have changed since the saved checkpoint.
    pub cache_append_valid: bool,
    /// End of the prefix restored for this generation. An initial response
    /// below it is stale and must not replace the longer cached prefix.
    pub cache_restored_through: Option<u32>,
    /// Items read from disk, waiting for the live snapshot to confirm.
    pub pending_cache: Option<PlaylistCache>,
    /// The copy on disk holds the whole list, perhaps of an older snapshot.
    /// It stays until a newer one is complete; part of one never replaces it.
    pub full_copy_on_disk: bool,
    /// Where a read for the copy kept whole is out while the list is shown
    /// far down: its rows go aside, never among those shown.
    pub aside_request: Option<u32>,
    /// Songs were added since the whole copy on disk was saved: it shows
    /// without its last page, which is read again and must match.
    pub append_check: Option<AppendCheck>,
    /// Since when the first page of songs waits to be asked for, until the
    /// copy on disk is known to be current, outdated or missing.
    pub first_page_waits: Option<std::time::Instant>,
    /// Songs added here that may sit beyond the loaded prefix. They are known
    /// members immediately, even before Spotify's next read catches up.
    pub local_additions: std::collections::BTreeSet<String>,
    /// Snapshot returned by the latest successful write. A lagging metadata
    /// read must not replace it with the snapshot from before that write.
    pub optimistic_snapshot: Option<String>,
    /// Writes still awaiting a result. Keep their optimistic rows in memory
    /// even when navigation moves beyond the usual page-cache limit.
    pub pending_writes: usize,
    /// A manual refresh waiting for pending writes and their snapshot to be
    /// confirmed before requesting replacement rows.
    pub refresh_after_write: bool,
    /// Number of metadata reads made while Spotify still reported the
    /// pre-write snapshot.
    pub snapshot_rechecks: u8,
    /// When to read the metadata again while Spotify still reports the
    /// pre-write snapshot.
    pub snapshot_recheck_at: Option<Instant>,
}

/// The songs a playlist's copy on disk holds, for the playlists a song is
/// already in: true only at `snapshot` and `total`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PlaylistHolds {
    pub snapshot: String,
    pub total: u32,
    /// The copy has every song, so a song missing from it is not there.
    pub whole: bool,
    pub songs: std::collections::HashSet<String>,
}

/// A contiguous playlist prefix on disk, valid for exactly one snapshot.
#[derive(Clone, Debug)]
pub struct PlaylistCache {
    pub snapshot: String,
    pub items: Vec<PlaylistItem>,
    pub total: u32,
    pub next_offset: Option<u32>,
    /// The on-disk prefix can accept new blocks without a full rewrite.
    pub appendable: bool,
}

/// Rows of a saved whole list that Spotify's newer, longer list must still
/// hold at `offset`, for only the songs after them to be read.
#[derive(Clone, Debug, PartialEq)]
pub struct AppendCheck {
    pub offset: u32,
    /// Each row's song and when it was added.
    pub rows: Vec<(Option<String>, Option<String>)>,
}

pub struct PlaylistCachePending {
    pub generation: u64,
    pub snapshot: String,
    pub through: u32,
    pub rows: usize,
    pub total: u32,
    pub replacing: bool,
}

#[derive(Default)]
pub struct AlbumPage {
    pub generation: u64,
    pub album: Loadable<Album>,
    pub prerelease: Option<crate::prerelease::Prerelease>,
    pub tracks: PagedList<Track>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DiscographyFilter {
    #[default]
    All,
    Albums,
    Singles,
    Compilations,
    AppearsOn,
}

impl DiscographyFilter {
    pub const ALL: [DiscographyFilter; 5] = [
        Self::All,
        Self::Albums,
        Self::Singles,
        Self::Compilations,
        Self::AppearsOn,
    ];

    pub fn label(self, locale: crate::i18n::Locale) -> std::borrow::Cow<'static, str> {
        use crate::i18n::{gettext, pgettext};
        match self {
            Self::All => pgettext(locale, "filter", "All"),
            Self::Albums => gettext(locale, "Albums"),
            Self::Singles => gettext(locale, "Singles & EPs"),
            Self::Compilations => gettext(locale, "Compilations"),
            Self::AppearsOn => gettext(locale, "Appears On"),
        }
    }

    pub fn groups(self) -> &'static str {
        match self {
            Self::All => "album,single,compilation",
            Self::Albums => "album",
            Self::Singles => "single",
            Self::Compilations => "compilation",
            Self::AppearsOn => "appears_on",
        }
    }
}

#[derive(Default)]
pub struct ArtistPage {
    pub artist: Loadable<Artist>,
    pub top_tracks: Loadable<Vec<Track>>,
    /// The pending or failed read can be retried once the session is ready.
    pub top_tracks_without_session: bool,
    /// Identity of the current request, allocated outside the page.
    pub top_tracks_generation: u64,
    pub albums: HashMap<String, PagedList<Album>>,
    pub related: Loadable<Vec<Artist>>,
    pub filter: DiscographyFilter,
    pub show_all_top: bool,
}

/// A radio page: the songs Spotify mixed for its seed, which are the songs
/// its Play button plays.
#[derive(Default)]
pub struct RadioPage {
    pub songs: Loadable<Vec<Track>>,
    /// The name and artwork known when the page opened, kept should the
    /// seed's own details be let go while the page stays.
    pub name: Option<String>,
    pub images: Vec<crate::api::models::Image>,
    /// Identifies the request whose answer may fill `songs`.
    pub generation: u64,
    /// A new mix is on its way; the songs shown stay until it arrives.
    pub refreshing: bool,
}

#[derive(Default)]
pub struct ShowPage {
    pub show: Loadable<Show>,
    pub episodes: PagedList<Episode>,
}

/// A table's sort, chosen by clicking a column heading.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct TableSort {
    pub column: SortColumn,
    pub ascending: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum SortColumn {
    Title,
    Album,
    Added,
    Duration,
    AddedBy,
    /// Spotify's play count, where the list shows one.
    Plays,
    /// The list's own order, for playing it reversed from the # heading.
    Index,
}

/// Playback and action context for a track row.
#[derive(Clone, Debug, PartialEq)]
pub enum RowContext {
    /// A Spotify context (playlist, album) that can be played from an offset.
    Context {
        uri: String,
        /// The playlist id when the user owns it, enabling removal.
        editable_playlist: Option<(String, Option<String>)>,
    },
    /// A loose list of tracks, played as a queue of URIs.
    Uris(Arc<[String]>),
    /// A Next up row. Playing it consumes that row and all rows before it.
    Queue,
    /// A sorted or filtered context view that plays the displayed rows.
    View {
        uris: Arc<[String]>,
        context_uri: String,
        /// The playlist id when the user can edit it, enabling removal.
        /// Screen positions no longer match server positions, so moves
        /// stay disabled; removal is URI-based and safe.
        editable_playlist: Option<(String, Option<String>)>,
    },
}

/// Track data held during a drag.
#[derive(Clone, Debug)]
pub struct DragTrack {
    pub title: String,
    /// Cover art for the drag preview.
    pub image: Option<String>,
    /// Full row data, so dropping can update an open playlist immediately.
    /// A picked table row carries the whole selection in table order.
    pub items: Vec<PlayableItem>,
    /// Source playlist ID and row index for moves within an editable playlist.
    pub from: Option<(String, u32)>,
    /// The editable playlist the rows were dragged from, however many there
    /// are. Several rows have no `from`, and dropping them back into their
    /// own playlist must not add copies of them (#669).
    pub source_playlist: Option<String>,
}

/// Where the playing songs come from, as the queue's header names it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlayingFrom {
    pub name: String,
    /// The page that opens on click, when there is one.
    pub page: Option<Page>,
}

/// Sidebar entry held during a drag.
#[derive(Clone, Debug)]
pub struct DragEntry {
    pub uri: String,
    pub title: String,
    pub image: Option<String>,
}

/// The Settings page's categories, one shown at a time.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum SettingsCategory {
    /// Account, Playback (with Spotify Soloist) and Sound.
    #[default]
    Listening,
    /// Library, Home and map, and Funnel.
    LibraryHome,
    Search,
    /// Appearance, Visualizers and the mini player.
    Look,
    /// Every folder's and playlist's color, and saved palettes (round 173).
    Colors,
    /// Vacuum, and what Sirensong keeps of what you did.
    Privacy,
    /// The window and system, the network, storage and About.
    System,
    /// Playlists deleted or taken out of the library, kept to put back
    /// (round 176).
    RecyclingBin,
}

impl SettingsCategory {
    pub const ALL: [Self; 8] = [
        Self::Listening,
        Self::LibraryHome,
        Self::Search,
        Self::Look,
        Self::Colors,
        Self::Privacy,
        Self::System,
        Self::RecyclingBin,
    ];

    pub fn label(self, locale: crate::i18n::Locale) -> std::borrow::Cow<'static, str> {
        use crate::i18n::gettext;
        match self {
            // Translators: A Settings category: the account, playback and the equalizer.
            Self::Listening => gettext(locale, "Listening"),
            // Translators: A Settings category: the Library, the Home map and Funnel.
            Self::LibraryHome => gettext(locale, "Library & Home"),
            Self::Search => gettext(locale, "Search"),
            // Translators: A Settings category: themes, the visualizers and the mini player's skins.
            Self::Look => gettext(locale, "Look & feel"),
            // Translators: A Settings category: the colors of folders and playlists, and saved palettes.
            Self::Colors => gettext(locale, "Colors"),
            // Translators: A Settings category: Vacuum, and what Sirensong keeps of what you did.
            Self::Privacy => gettext(locale, "Privacy"),
            // Translators: A Settings category: the window, the network, storage and About.
            Self::System => gettext(locale, "System"),
            // Translators: A Settings category: playlists deleted or taken out
            // of the Library, kept by Sirensong so they can be put back.
            Self::RecyclingBin => gettext(locale, "Recycling bin"),
        }
    }
}

/// A palette's card on the Colors page (round 173): a saved palette, by
/// its number ([`crate::settings::SavedPalette::id`]), or a built-in one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PaletteChoice {
    Saved(u64),
    Sunset,
    SeaGlass,
    /// No colors of their own: the map's rainbow.
    Automatic,
}

/// A read that takes many requests to Spotify, asked about first.
#[derive(Clone, Debug, PartialEq)]
pub enum HeavyRead {
    /// Relations reading these playlists' songs: each id with its song count.
    Relations(Vec<(String, u32)>),
}

#[derive(Clone, Debug)]
pub enum Dialog {
    /// A page's header cover, enlarged. Clicking anywhere or Esc closes it.
    CoverArt {
        /// The largest artwork Spotify has.
        url: String,
        /// The header's own artwork, already loaded, shown until `url` is.
        shown: Option<String>,
        title: String,
    },
    CreatePlaylist {
        name: String,
        public: bool,
        add_uris: Vec<String>,
        /// Made from a folder's menu: it goes into that folder and the
        /// page shown stays.
        into: Option<crate::folders::NewIn>,
    },
    EditPlaylist {
        cover: crate::playlist_cover::Draft,
        id: String,
        name: String,
        description: String,
        /// `None` while nothing has said whether the playlist is public;
        /// left untouched on save unless the switch is used.
        public: Option<bool>,
    },
    ConfirmDeletePlaylist {
        id: String,
        name: String,
        owned: bool,
    },
    /// Take one playlist out of the recycling bin for good.
    ConfirmDeleteFromBin {
        /// The copy's key.
        key: String,
        /// The playlist's id.
        id: String,
        name: String,
    },
    /// Take every playlist out of the recycling bin for good: the copies
    /// listed when it was asked, by key. `restoring` more were being put
    /// back then, and stay.
    ConfirmEmptyBin {
        keys: Vec<String>,
        restoring: usize,
    },
    /// Turning off Keep deleted playlists forever takes `count` copies
    /// older than 90 days out of the recycling bin at once.
    ConfirmBinPrune {
        count: usize,
    },
    /// Spotify no longer has a playlist in the recycling bin: offer to
    /// make it again as a new one. `local` songs can't go in.
    RestoreAsNew {
        /// The copy's key.
        key: String,
        /// The playlist's id.
        id: String,
        name: String,
        local: usize,
    },
    /// Name a new folder, or rename the folder `id` names.
    NameFolder {
        /// The folder being renamed; `None` makes a new one.
        id: Option<String>,
        name: String,
        /// Where a new folder goes.
        place: crate::folders::Place,
        /// A playlist a new folder takes in straight away.
        adopt: Option<String>,
        /// The folder is in Sirensong custom order's own tree.
        local: bool,
    },
    /// Ask before taking a folder away; its playlists stay.
    ConfirmRemoveFolder {
        id: String,
        name: String,
        /// The folder is in Sirensong custom order's own tree.
        local: bool,
    },
    /// Ask before letting go of every play kept.
    ConfirmClearHistory,
    /// Signing out with Ask on sign-out on: keep or clear the song details
    /// and likes kept for the account.
    ConfirmSignOutKept,
    /// Ask before a read that takes many requests to Spotify: about how
    /// many, for how many playlists, and whether to ask again.
    ConfirmHeavyRead {
        read: HeavyRead,
        playlists: u32,
        requests: u32,
        never_ask: bool,
    },
    /// The search log: its searches grouped by query, newest first, or what
    /// the query `open` found; `clearing` while it asks before forgetting
    /// them all.
    SearchLog {
        open: Option<usize>,
        clearing: bool,
    },
    /// Sirensong custom order and Spotify's both changed apart: what each
    /// side changed, as lines to read, to choose between them.
    LibraryConflict {
        spotify: Vec<String>,
        local: Vec<String>,
    },
    ConfirmPlaylistDuplicates {
        playlist_id: String,
        playlist_name: String,
        items: Vec<PlayableItem>,
        position: Option<u32>,
        duplicate_uris: Vec<String>,
    },
    Shortcuts,
    /// The signed-in account is not Premium, so nothing will play.
    PremiumNeeded,
    /// On a phone, what signing in for playback tells Spotify, before it.
    PlaybackNotice,
    /// Introduce personal Spotify apps to eligible listeners once.
    PersonalAppIntro,
    /// The last run ended in a crash: what is known about it, made safe to
    /// paste ([`crate::crash_report`]), with a button that copies it.
    LastCrash { report: String },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ToastKind {
    Info,
    Error,
}

#[derive(Clone, Debug)]
pub struct Toast {
    pub message: String,
    pub kind: ToastKind,
    pub created: Instant,
    /// The playlist change a failure notice is about. Such a notice stays
    /// until dismissed, and offers Retry when `retry` is set.
    pub write: Option<u64>,
    pub retry: bool,
    /// The notice offers Undo, for the Library edit just made.
    pub undo: bool,
    /// The notice offers Undo that takes back a playlist change Spotify
    /// just confirmed, by this action: the songs an add put in, out again.
    pub take_back: Option<Box<Action>>,
}

impl Toast {
    /// Whether the notice stays until dismissed rather than fading.
    pub fn sticky(&self) -> bool {
        self.write.is_some() && self.kind == ToastKind::Error
    }

    /// How long a fading notice shows. One with Undo stays longer, so its
    /// button can be reached.
    pub fn lifetime(&self) -> std::time::Duration {
        std::time::Duration::from_millis(if self.undo || self.take_back.is_some() {
            8_000
        } else {
            3_200
        })
    }

    /// Whether the notice takes clicks: one that stays, or one with Undo.
    pub fn has_buttons(&self) -> bool {
        self.sticky() || self.undo || self.take_back.is_some()
    }
}

/// A playlist row's standing with Spotify while a change to it is not yet
/// confirmed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RowSync {
    /// Sent, or about to be, and not yet answered.
    Waiting,
    /// Picked for removal and not yet gone from Spotify: the row stays,
    /// dimmed, until Spotify answers.
    Removing,
    /// Refused or lost, with the reason.
    Failed(String),
}

/// Actions emitted while drawing and applied afterward to avoid borrow conflicts.
#[derive(Clone, Debug)]
pub enum Action {
    Open(Page),
    /// Sends a refused playlist change again, from its notice.
    RetryPlaylistChange(u64),
    /// Closes a refused playlist change's notice and takes away its rows.
    DismissPlaylistChange(u64),
    /// Opens the radio of a song shown in a list, after caching the row's
    /// song so the page has its name and cover (#644).
    OpenSongRadio {
        uri: String,
        track: Box<Track>,
    },
    /// Extracts a page's tint while its library row is hovered.
    PrepareTint(String),
    OpenUri(String),
    /// A Spotify link from outside the app: its page opens and the window
    /// comes forward, once the account is signed in.
    OpenLink(String),
    Back,
    Forward,
    /// Takes back the newest Library edit (a move, or a folder made,
    /// renamed or removed).
    Undo,
    /// Makes again the Library edit taken back last.
    Redo,
    /// Opens a page in the Library's pane, in place of the Library.
    OpenInLibraryPane(Page),
    /// What the page in the Library's pane asked for: it opens and goes back
    /// there, not in the middle.
    InLibraryPane(Box<Action>),
    /// What the page in an extra pane asked for: it opens and goes back
    /// there.
    InPane(usize, Box<Action>),
    /// Opens a page in a pane of its own after the others.
    OpenInNewPane(Page),
    /// A click or Enter in `pane` asked for `page`: it opens there, or with
    /// Ctrl in another pane, with Ctrl+Shift in a new one.
    OpenFrom {
        pane: Pane,
        page: Page,
    },
    /// Opens a page in the pane named, whatever keys are held: a menu's
    /// "Open in pane N".
    OpenInPane {
        pane: Pane,
        page: Page,
    },
    /// Closes an extra pane.
    CloseExtraPane(usize),
    /// Moves an extra pane to another place among them.
    MoveExtraPane {
        from: usize,
        to: usize,
    },
    /// A change to how the Library looks, asked for in pane 1: it applies to
    /// pane 1's look, not pane 2's.
    InMiddleLibrary(Box<Action>),
    /// Shows the Library in its pane again.
    LeaveLibraryPage,
    /// Changes places between the Library pane's page and the middle's.
    SwapLibraryPage,
    PlayContext {
        uri: String,
        offset_uri: Option<String>,
        offset_index: Option<u32>,
    },
    /// Search one kind of thing and play the best match, as
    /// `spotifast play-search` asks. Queued like the other play actions so
    /// it takes precedence in the order it was asked for.
    PlaySearch {
        kind: String,
        query: String,
    },
    /// The match a play-search found, played only if nothing has taken
    /// precedence since: a newer play queued in the same frame as the
    /// answer must still win.
    PlaySearchMatch {
        uri: String,
        serial: u64,
    },
    /// Play one episode, from `resume_ms` when the row, card or button
    /// that asked showed it as started.
    PlayEpisode {
        uri: String,
        resume_ms: Option<u32>,
    },
    PlayUris {
        uris: Vec<String>,
        index: u32,
    },
    PlayFromRow {
        context: RowContext,
        uri: String,
        index: u32,
    },
    ShufflePlay(String),
    TogglePlay,
    Next,
    Previous,
    Seek(u32),
    SeekBy(i64),
    SetVolume(u8),
    /// Preview volume locally during a drag; send it to Spotify on release.
    PreviewVolume(u8),
    VolumeBy(i8),
    ToggleMute,
    ToggleShuffle,
    CycleRepeat,
    SetShuffle(bool),
    /// How Shuffle orders songs played on this computer (#168).
    SetShuffleMode(crate::settings::ShuffleMode),
    /// Settings, at the Shuffle section.
    OpenShuffleSettings,
    SetRepeat(crate::player::RepeatMode),
    AddToQueue {
        uri: String,
        label: String,
    },
    ToggleSaved(String),
    /// Queue several songs in order and show one notification.
    QueueMany {
        songs: Vec<(String, String)>,
    },
    /// Put songs first in the manual queue, in order, only on this computer.
    PlayNext {
        items: Vec<PlayableItem>,
    },
    /// Move a row within the manually queued "Playing next" section, from a
    /// drag dropped back on the queue. Only applied while the local player
    /// is the active target; see [`crate::app::App::queue_locally_reorderable`].
    MoveInQueue {
        from: usize,
        to: usize,
    },
    /// Insert dragged songs into "Playing next" at a position, instead of
    /// always appending like `QueueMany`. Falls back to appending when the
    /// local player is not the active target.
    InsertInQueue {
        items: Vec<PlayableItem>,
        position: usize,
    },
    /// Take rows out of the manually queued "Playing next" section, each
    /// named by its index in the queue and the song it holds there. Only
    /// applied while the local player is the active target; see
    /// [`crate::app::App::queue_locally_reorderable`].
    RemoveFromQueue {
        rows: Vec<(usize, String)>,
    },
    /// Set saved state for several songs explicitly.
    SetSavedMany {
        uris: Vec<String>,
        saved: bool,
    },
    AddToPlaylist {
        playlist_id: String,
        playlist_name: String,
        items: Vec<PlayableItem>,
    },
    /// Every song of the playlist `from`, added to another playlist once all
    /// of them have been read.
    AddPlaylistToPlaylist {
        from: String,
        playlist_id: String,
        playlist_name: String,
    },
    /// Every song of the album with the id `album`, added to a playlist once
    /// all of them have been read.
    AddAlbumToPlaylist {
        album: String,
        album_name: String,
        playlist_id: String,
        playlist_name: String,
    },
    /// Copy dragged songs into an open playlist at an absolute position.
    InsertInPlaylist {
        playlist_id: String,
        position: u32,
        items: Vec<PlayableItem>,
    },
    ConfirmAddToPlaylist {
        playlist_id: String,
        playlist_name: String,
        items: Vec<PlayableItem>,
        position: Option<u32>,
    },
    /// Done in the heart's checklist, for all its playlists at once: `item`
    /// goes into each of `add` (id and name) and out of each of `remove`.
    /// Playlists that may hold it already ask in turn, one after another.
    UpdatePlaylists {
        item: Box<PlayableItem>,
        add: Vec<(String, String)>,
        remove: Vec<String>,
    },
    RemoveFromPlaylist {
        playlist_id: String,
        uris: Vec<String>,
        /// The picked rows' server positions, one for each of `uris`, when
        /// the view knows them; empty otherwise. With them, a song the list
        /// holds more than once loses only the picked copies.
        positions: Vec<u32>,
    },
    MoveInPlaylist {
        playlist_id: String,
        from: u32,
        to: u32,
        /// The song the row at `from` held when the move began. A row that
        /// holds another by the time the move is made (a reload in
        /// between) moves nothing (round 187).
        uri: String,
    },
    ShowDialog(Dialog),
    CloseDialog,
    CreatePlaylist {
        name: String,
        public: bool,
        add_uris: Vec<String>,
    },
    ChoosePlaylistCover(String),
    UploadPlaylistCover(String),
    /// Picture… in a folder's menu: the file chooser for its picture, by
    /// folder id (round 182).
    ChooseFolderPicture(String),
    /// Remove picture in a folder's menu, by folder id.
    RemoveFolderPicture(String),
    UpdatePlaylist {
        id: String,
        name: String,
        description: String,
        public: Option<bool>,
    },
    DeletePlaylist(String),
    /// Put a playlist in the recycling bin back in the library, by its
    /// copy's key.
    RestoreFromBin(String),
    /// Make a playlist in the recycling bin again as a new one, by its
    /// copy's key.
    RecreateFromBin(String),
    /// Take these copies, by key, out of the recycling bin for good.
    DeleteFromBin(Vec<String>),
    /// Keep deleted playlists forever, or not. Turning it off asks first
    /// when copies would go at once, unless `confirmed`.
    SetRecycleBinForever {
        forever: bool,
        confirmed: bool,
    },
    Transfer(String),
    /// Send the account to a receiver found on the local network.
    ActivateReceiver(Box<crate::zeroconf::Receiver>),
    RefreshDevices,
    /// List this computer's audio outputs for the device picker.
    ListOutputDevices,
    /// Start Spotifast when the person logs in, this way, or not at all.
    SetStartWithComputer(Option<fastframe_autostart::Start>),
    /// Play through this output, by name; `None` is the system default.
    SetAudioDevice(Option<String>),
    /// Empty Next up of its queued songs, keeping the context's own.
    ClearQueue,
    /// Save the current and upcoming queue as a playlist.
    SaveQueueAsPlaylist,
    /// Save a radio page's songs to a new playlist, by the seed's URI.
    SaveRadio(String),
    /// Hide a song in one of Spotify's playlists, or show it again (#779).
    SetHiddenInPlaylist {
        playlist_uri: String,
        track_uri: String,
        hidden: bool,
    },
    RefreshQueue,
    CopyLink(String),
    /// Copy plain text, such as a song title or its artists.
    CopyText(String),
    /// Copy picked songs' links, one per line, and remember the songs so a
    /// paste of the same links can show their rows at once.
    CopySongs(Vec<PlayableItem>),
    /// Append the Spotify song links in pasted text to an editable playlist.
    PasteSongs {
        playlist_id: String,
        text: String,
    },
    /// Open a web page in the browser.
    OpenUrl(String),
    /// Read page metadata after drawing, with the existing per-URI retry guard.
    RequestPlayCounts(String),
    SetPrereleaseSaved {
        uri: String,
        saved: bool,
    },
    OpenInSpotify(String),
    Search(String),
    /// The search field was emptied or its selection typed over, so the
    /// next query starts a new run of typing.
    EndSearchRun,
    ForgetSearch(String),
    SetSearchFilter(SearchFilter),
    SetTopPeriod(TopPeriod),
    FocusSearch,
    LoadMore(Page),
    LoadWindow {
        page: Page,
        position: u32,
    },
    RetryWindow(Page),
    LoadMoreRecents,
    ReloadRecents,
    /// Shows Recents again from what is loaded, as after the count of
    /// repeats is turned on or off.
    RebuildRecents,
    SetQueueTab(QueueTab),
    LoadMoreArtistAlbums(String),
    SetDiscographyFilter {
        artist_id: String,
        filter: DiscographyFilter,
    },
    ToggleShowAllTop(String),
    Reload(Page),
    /// Reads again what is on show: the Library, the page in every pane,
    /// the queue and the devices. A page still being read is left to finish.
    RefreshAll,
    SignIn,
    CancelSignIn,
    SignOut,
    /// Add, replace, or remove the optional personal Web API app.
    ConfigurePersonalWebApp,
    OpenPersonalAppSetup,
    /// The listener closed the "Spotify is being slow" banner.
    CloseSlowBanner,
    /// The listener closed the banner saying Spotify refused a song's
    /// audio key.
    CloseAudioKeyBanner,
    /// Opens the device picker, to play on a device that fetches its own
    /// audio. Unlike [`Action::ToggleDevicesPopup`] it never closes it.
    PlayOnAnotherDevice,
    ToggleSidebar,
    ToggleQueuePanel,
    ToggleLyricsPanel,
    /// Moves the lyrics into a window of their own (`true`), or back into
    /// the side panel (`false`).
    PopOutLyrics(bool),
    /// Show or hide what friends are listening to, in the right panel.
    ToggleFriendsPanel,
    /// The relation graph shows these playlists, each with its song
    /// count: read the songs of any not yet read.
    WantRelationSongs(Vec<(String, u32)>),
    /// Ask before `read`, which takes about `requests` requests for
    /// `playlists` playlists.
    AskHeavyRead {
        read: HeavyRead,
        playlists: u32,
        requests: u32,
    },
    /// Go ahead with `read`; with `never_ask`, never ask again.
    AllowHeavyRead {
        read: HeavyRead,
        never_ask: bool,
    },
    /// Not now: ask again only when asked to.
    DeclineHeavyRead,
    /// Ask about Relations' read again, from its bar.
    ReconsiderHeavyRead,
    /// Open the picker window for `PickTarget`, showing `PickView`.
    OpenPicker(PickTarget, PickView),
    /// Show the open picker's choices another way.
    SetPickerView(PickView),
    /// Close the picker window.
    ClosePicker,
    /// How the relation graph measures relations.
    SetMapRelation(crate::settings::RelationMode),
    /// The lyrics' words at this share of their usual size.
    SetLyricsScale(f32),
    /// Ask LRCLIB for the lyrics Spotify lacks, or never.
    SetLyricsFromLrclib(bool),
    SetLyricsWordFill(bool),
    /// Whether letting go of a lyric line's marker plays from its new time.
    SetLyricsPlayFromMoved(bool),
    /// Move a side panel to an edge of the window, before the `index`th
    /// panel already there counted from the edge, or after them all.
    PlaceSidePanel {
        panel: crate::settings::SidePanel,
        edge: crate::settings::PanelEdge,
        index: usize,
    },
    SetLyricsFullscreen(bool),
    LyricsLineShown(Option<usize>),
    FollowLyrics,
    PauseLyricsFollow,
    RetryLyrics,
    ToggleDevicesPopup,
    /// Ask GitHub for the latest release and report the result to the user.
    CheckForUpdates,
    ShowUpdate,
    DownloadUpdate,
    InstallUpdate,
    SettingsChanged,
    SetTheme(crate::settings::ThemeChoice),
    /// Draw the interface in this language from the next frame on.
    SetLanguage(crate::settings::LanguageChoice),
    OpenThemesFolder,
    SetCustomTheme(String),
    /// Follow system shows this palette file (or Spotifast's own with
    /// `None`) while the system is in this appearance.
    SetPairTheme(fastframe_theme::Base, Option<String>),
    ReloadThemes,
    SetLibraryByYou(bool),
    /// The order of a Library that lists more than one kind.
    SetLibraryMixedSort(crate::settings::LibrarySort),
    /// Keep each kind together in a Library of more than one kind, or mix
    /// them in one list.
    SetLibraryGroupKinds(bool),
    /// The kinds ticked in the Library's filters; none ticked lists them all.
    SetLibraryKinds(Vec<crate::settings::LibraryShelf>),
    /// How the Home map draws the folders.
    /// The results a new search opens on, chosen in Settings.
    SetSearchDefault(SearchFilter),
    /// Tree or Circles, for the Library's map (`side`) or Home's, or both
    /// while they share one.
    SetMapLayout {
        layout: crate::settings::MapLayout,
        side: bool,
    },
    /// What the Home map does with the rest while a folder is open
    /// (`folder`), or with what the Library's filters leave out.
    SetMapFocus {
        folder: bool,
        focus: crate::settings::MapFocus,
    },
    /// Size the Home map's nodes by the time listened to them.
    SetMapListening(bool),
    /// Show a page Vacuum hides, by its encoded page, until restart.
    VacuumShowAnyway(String),
    /// Open the guessing game, ready to play from a source: a playlist's or
    /// album's URI, Liked Songs' collection, or the whole library.
    OpenGame(Option<String>),
    /// Start a game from a source.
    StartGame(String),
    /// How the next game is played.
    SetGameSetup(crate::game::Setup),
    /// Stop guessing the song and show what it is.
    RevealRound,
    /// The game's next song.
    NextGameSong,
    /// Stop the game; the music plays on.
    EndGame,
    /// Play the game's songs not played yet, after another song.
    ContinueGame,
    /// Ask for the songs a game would play from a source.
    LoadGameSongs(String),
    /// Tick, or untick, a category got, in Name it after the reveal.
    TickRound(crate::game::Category),
    /// Pick a cell of the cover grid.
    PickCover(usize),
    /// Say the cover's main colour.
    PickColour(crate::game::Colour),
    /// Switch Vacuum on or off.
    SetVacuum(bool),
    /// Shift+V: the player bar's visualizer to its next kind (spectrum,
    /// waveform, both), never off, named in a toast.
    NextPlayerBarVis,
    SetLibrarySort {
        shelf: crate::settings::LibraryShelf,
        sort: crate::settings::LibrarySort,
    },
    /// A folder's or a playlist's own colour, as `#RRGGBB`, under its key
    /// in [`crate::settings::Settings::item_colours`]: `folder:` and the
    /// folder's id, or the playlist's URI.
    SetItemColour {
        key: String,
        colour: String,
    },
    /// Back to automatic: the colour the map gives it, or its folder.
    ClearItemColour(String),
    /// A colour chosen with Color…, first among the recent colours.
    RememberColour(String),
    /// Several folders and playlists at once, from the Colors page (round
    /// 173): each kept under `keys` takes `colour`, or with none its
    /// automatic colour. One step for Undo; a later change from the same
    /// colour panel, `token`, joins it.
    SetColours {
        keys: Vec<String>,
        colour: Option<String>,
        token: Option<u64>,
    },
    /// A palette's card pressed on the Colors page: its colours become the
    /// Library's, after the palette in use keeps the ones there now.
    UsePalette(PaletteChoice),
    /// The colours there now, kept as a new palette by this name, in use.
    SavePaletteAs(String),
    /// The saved palette of this number, renamed.
    RenamePalette {
        id: u64,
        to: String,
    },
    DeletePalette(u64),
    /// Asks for a palette's file to add.
    ImportPalette,
    /// Asks where to save the saved palette of this number as a file.
    ExportPalette(u64),
    /// Paint mode on or off in a Library pane (round 172): pane 1's, in
    /// the middle, or pane 2's.
    SetPaint {
        middle: bool,
        on: bool,
    },
    /// The colour presses give in that pane's paint mode, as `#RRGGBB`;
    /// none gives the automatic colour back.
    SetPaintColour {
        middle: bool,
        colour: Option<String>,
    },
    /// A colour chosen with More colors…, as its panel closes: it goes
    /// first on that pane's paint bar.
    KeepPaintColour {
        middle: bool,
        colour: String,
    },
    /// A press in that pane's paint mode on the folder or playlist kept
    /// under `key`: it takes the paint colour, or, with it already, its
    /// automatic colour again. One step for Undo.
    PaintItem {
        middle: bool,
        key: String,
    },
    SetLibraryGrid(bool),
    /// Show the Library as the map in the sidebar, or as it was.
    SetLibraryMap(bool),
    ToggleLibraryFolder(String),
    /// Show only what a folder holds in the sidebar, as Spotify does when a
    /// folder is opened; `None` goes back to the whole library.
    EnterLibraryFolder(Option<String>),
    /// Change the account's playlist folders, shown at once and sent to
    /// Spotify.
    EditFolders(crate::folders::FolderEdit),
    /// A change to Sirensong custom order's own tree.
    EditLibraryTree(crate::folders::FolderEdit),
    /// Settles a conflict between the custom order and Spotify's: `true`
    /// keeps this computer's and sends it to Spotify.
    ResolveLibraryConflict(bool),
    /// Keep Sirensong custom order in step with Spotify's, or not.
    SetLibrarySync(bool),
    ArrangeLibrary {
        pinned: Vec<String>,
        /// A drag outside the pin block selects this local playlist order.
        playlist_order: Option<Vec<String>>,
    },
    SetSoloist(bool),
    RetrySoloist,
    StartSoloistSetup,
    EnableSoloist,
    LeaveSoloistSetup,
    FinishSoloistSetup,
    UseBuiltInPlayer,
    RestartEngine,
    /// Rebuild the HTTP client with the proxy in settings. Local playback
    /// restarts only when its HTTP proxy changed.
    ApplyProxy,
    ProxyEdited,
    EnablePlayback,
    /// Sign in for playback, after the notice about it where there is one.
    ConfirmPlayback,
    ShowWindow,
    HideWindow,
    ClearArtCache,
    /// Deletes every kept waveform.
    ClearWaveforms,
    ClearAudioCache,
    /// How long unused copies of what came from Spotify are kept.
    SetKeepLevel(crate::settings::KeepLevel),
    /// Keep a playlist whole on disk, or stop.
    SetFullCopy(String, bool),
    /// Delete the copies that went unused, now and from now on.
    DeleteUnusedCopies,
    /// Delete the saved playlists, Liked Songs, Library, Home and lyrics.
    ClearSaved,
    /// Everything kept by Keep on this computer is asked again when used.
    RefreshKept,
    /// Delete the song details and likes kept for the account.
    ClearKept,
    /// Sign out, after the store's question: clear it first or keep it.
    SignOutKept {
        clear: bool,
    },
    /// Sign out without asking again.
    SignOutNow,
    /// Clear local play history.
    ClearPlayHistory,
    /// Forget every search the search log keeps.
    ClearSearchLog,
    /// Show this category of the Settings page, from its top.
    SetSettingsCategory(SettingsCategory),
    /// Open or close the Winamp window.
    ToggleWinampWindow,
    /// The pointer or a key on a view of a Windows Media Player skin.
    WmpInput {
        view: u32,
        input: crate::skin::wmp::runtime::Input,
        modifiers: crate::skin::wmp::runtime::Modifiers,
    },
    /// Select a skin, or the built-in skin for `None`.
    SetSkin(Option<String>),
    /// Install and select a skin file.
    InstallSkin(std::path::PathBuf),
    /// Screen pixels per skin pixel in the Winamp window.
    SetSkinScale(u8),
    ToggleWinampOnTop,
    SetWinampTaskbar(bool),
    /// Windows: draw Spotifast's own title bar instead of the standard one.
    SetCustomTitlebar(bool),
    OpenSkinsFolder,
    /// Pick a folder for local files to play from, beside any others.
    ChooseLocalFilesFolder,
    /// Pick songs to copy into Spotifast's own local files folder.
    AddLocalFiles,
    /// Stop playing local files from this folder.
    RemoveLocalFilesFolder(std::path::PathBuf),
    /// Open a local files folder in the file manager.
    OpenLocalFilesFolder(std::path::PathBuf),
    /// Read the local files folders again, for songs added or removed.
    RescanLocalFiles,
    /// Pick a different skin each time the mini player opens.
    SetRandomSkin(bool),
    /// Cycle bars, scope, and off.
    CycleVisualiser,
    /// A click on the player bar's empty space: spectrum, waveform, off.
    CyclePlayerBarVis,
    /// Set the visualizer mode directly.
    SetVisualiser(crate::settings::VisMode),
    /// Open or close the playlist window under the mini player.
    ToggleWinampPlaylist,
    /// The playlist window's height, in skin pixels.
    SetPlaylistHeight(u32),
    /// Open or close the equalizer window under the mini player.
    ToggleWinampEq,
    /// Switch the equalizer's effect on the sound on or off.
    ToggleEq,
    SetEqBand(usize, f32),
    SetEqPreamp(f32),
    /// One of Winamp's presets, by its place in the list.
    ApplyEqPreset(usize),
    /// A preset saved here, by name: its preamp and bands.
    ApplyUserEqPreset(String),
    /// Save the preamp and bands as a preset of this name, replacing one
    /// already saved under it.
    SaveEqPreset(String),
    /// Forget a saved preset, by name.
    DeleteEqPreset(String),
    /// Show these colours while they are being edited, or stop editing.
    SetThemeDraft(Option<crate::theme::Palette>),
    /// Save the colours being edited as a theme of this name, and use it.
    SaveThemeDraft(String),
    /// Read the presets saved in Spotify's desktop app on this computer,
    /// replacing those the last import found.
    ImportSpotifyEqPresets,
    /// A preset imported from Spotify's app, by name.
    ApplySpotifyEqPreset(String),
    /// The balance, -1 all left to 1 all right.
    SetBalance(f32),
    ToggleMono,
    /// Roll the playlist window up to its title bar, or down again.
    ToggleWinampPlaylistShade,
    /// Roll the equalizer window up to its title bar, or down again.
    ToggleWinampEqShade,
    /// Close the window the way its close button does: into the tray when
    /// that is on, out of the app otherwise.
    CloseWindow,
    /// Roll the main window up to its title bar, or down again.
    ToggleWinampShade,
    /// Open or close the MilkDrop window.
    ToggleWinampMilkdrop,
    /// Move the MilkDrop picture in the skinned window on or back a preset.
    MilkdropEffect(i32),
    /// Take the skinned MilkDrop window to full screen, in the plain window.
    MilkdropFullscreen,
    /// MilkDrop alone in the window, from full screen lyrics.
    EnterImmersive,
    /// Full screen lyrics back as they were.
    LeaveImmersive,
    /// Puts MilkDrop behind full screen lyrics, or the cover's art back.
    ToggleLyricsMilkdrop,
    /// The size of the picture in the skinned MilkDrop window, in points.
    SetMilkdropPanel(u32),
    /// How long each MilkDrop preset plays, in seconds.
    SetMilkdropSeconds(u32),
    SetMilkdropScale(u32),
    /// How many frames a second the MilkDrop window draws; 0 is uncapped.
    SetMilkdropFps(u32),
    OpenMilkdropFolder,
    /// Fetch one of projectM's preset packs into the folder, by its place
    /// in the list.
    DownloadMilkdropPack(usize),
    Quit,
}

#[cfg(test)]
mod finite_scroll_tests {
    use super::*;

    fn page(offset: u32, count: u32, total: u32) -> Page_<u32> {
        Page_ {
            items: (offset..offset + count).collect(),
            offset,
            limit: count,
            total,
            next: (offset + count < total).then(|| "next".into()),
        }
    }

    #[test]
    fn a_failed_backward_window_can_retry_from_the_end() {
        let mut list = PagedList::default();
        list.absorb(950, page(950, 50, 1000));
        assert_eq!(list.next_offset, None);
        assert_eq!(list.window_at(920, 50), Some(900));
        list.fail("Offline".into());
        assert!(list.can_load_more());
        assert_eq!(list.window_request, Some(900));
    }

    #[test]
    fn late_cache_preserves_an_adjacent_request_and_its_cached_tail() {
        let mut list = PagedList::default();
        list.absorb(0, page(0, 50, 1000));
        list.window_at(60, 50);
        list.adopt_cached_prefix((0..500).collect(), 1000, Some(500));
        assert!(list.loading);
        list.absorb(50, page(50, 50, 1000));
        assert_eq!(list.items.len(), 500);
        assert_eq!(list.items[60], 60);
    }

    #[test]
    fn catalog_pages_keep_rows_when_nulls_shorten_a_page() {
        let mut list = PagedList::default();
        list.absorb(0, page(0, 49, 100));
        list.absorb(50, page(50, 50, 100));
        assert_eq!(list.base_offset, 0);
        assert_eq!(list.items.len(), 99);
        assert_eq!(list.items[0], 0);
    }

    #[test]
    fn distant_windows_keep_the_total_and_return_without_a_request() {
        let mut list = PagedList::default();
        list.absorb(0, page(0, 50, 1000));
        assert_eq!(list.window_at(720, 50), Some(700));
        assert_eq!(list.total, Some(1000));
        list.absorb(700, page(700, 50, 1000));
        assert_eq!(list.items[20], 720);
        assert_eq!(list.window_at(10, 50), None);
        assert_eq!(list.base_offset, 0);
        assert_eq!(list.items[10], 10);
        assert_eq!(list.window_at(720, 50), None);
        assert_eq!(list.base_offset, 700);
    }

    #[test]
    fn adjacent_windows_join_in_both_directions() {
        let mut list = PagedList::default();
        list.absorb(0, page(0, 50, 200));
        assert_eq!(list.window_at(55, 50), Some(50));
        list.absorb(50, page(50, 50, 200));
        assert_eq!(list.base_offset, 0);
        assert_eq!(list.items, (0..100).collect::<Vec<_>>());
        assert_eq!(list.window_at(155, 50), Some(150));
        list.absorb(150, page(150, 50, 200));
        assert!(!list.is_complete());
        assert_eq!(list.window_at(120, 50), Some(100));
        list.absorb(100, page(100, 50, 200));
        assert_eq!(list.items, (0..200).collect::<Vec<_>>());
        assert!(list.is_complete());
    }

    #[test]
    fn overlapping_initial_album_page_is_replaced_by_the_full_window() {
        let mut list = PagedList::default();
        list.absorb(0, page(0, 20, 200));
        assert_eq!(list.window_at(25, 50), Some(0));
        list.absorb(0, page(0, 50, 200));
        assert!(
            list.windows.is_empty(),
            "superseded prefix must not stay cached"
        );
    }

    #[test]
    fn filling_a_partial_window_keeps_existing_rows_visible() {
        let mut list = PagedList::default();
        list.absorb(0, page(0, 49, 1000));
        assert_eq!(list.window_at(49, 50), Some(0));
        assert_eq!(list.items, (0..49).collect::<Vec<_>>());
        list.absorb(0, page(0, 50, 1000));
        assert_eq!(list.items, (0..50).collect::<Vec<_>>());
    }

    #[test]
    fn overlapping_windows_keep_server_positions_after_an_edit() {
        let mut list = PagedList::default();
        list.absorb(701, page(701, 50, 1000));
        assert_eq!(list.window_at(700, 50), Some(700));
        assert_eq!(
            list.items[0], 701,
            "loaded songs stay visible during the request"
        );
        list.absorb(700, page(700, 50, 1000));
        assert_eq!(list.base_offset, 700);
        assert_eq!(list.items, (700..751).collect::<Vec<_>>());
    }

    #[test]
    fn failed_window_does_not_retry_every_frame() {
        let mut list = PagedList::default();
        list.absorb(0, page(0, 50, 200));
        assert_eq!(list.window_at(150, 50), Some(150));
        assert_eq!(list.window_at(150, 50), None);
        list.fail("offline".into());
        assert_eq!(list.window_at(150, 50), None);
    }
}

/// What a picker window chooses a place for.
#[derive(Clone, Debug)]
pub enum PickTarget {
    /// A playlist or folder to move into a folder, by its row.
    Folder(crate::folders::Row),
    /// Songs in hand, to add to a playlist.
    AddItems(Vec<crate::api::models::PlayableItem>),
    /// Every song of the playlist with this id, to add to another.
    AddPlaylist(String),
    /// Every song of the album with this id and name, to add to a playlist.
    AddAlbum { id: String, name: String },
}

/// How a picker window shows what can be chosen: a list, or the map in
/// one of its layouts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PickView {
    List,
    Map(crate::settings::MapLayout),
}

/// The picker window open over the page: what it chooses for, how it shows
/// the choices, and what its search box holds.
#[derive(Clone, Debug)]
pub struct Picker {
    pub target: PickTarget,
    pub view: PickView,
    pub query: String,
}

/// One of the panes pages stand in, on the desktop.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pane {
    /// Pane 1, in the middle.
    Middle,
    /// Pane 2, the Library's.
    Library,
    /// A pane opened after the others, by its place among them.
    Extra(usize),
}

impl Pane {
    /// The number the pane goes by in menus: 1 in the middle, 2 the
    /// Library's, 3 on for those after.
    pub fn number(self) -> usize {
        match self {
            Pane::Middle => 1,
            Pane::Library => 2,
            Pane::Extra(index) => index + 3,
        }
    }
}
