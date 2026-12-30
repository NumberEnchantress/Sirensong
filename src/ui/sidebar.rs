//! The left panel: navigation and Your Library.

use egui::{Align, CornerRadius, Frame, Layout, Margin, Rect, Sense, Vec2, pos2, vec2};

use crate::app::App;
use crate::folders::{FolderEdit, Place, Row};
use crate::i18n::{Locale, gettext};
use crate::model::{Action, Dialog, DragEntry, DragTrack, Loadable, Page};
use crate::player::RootlistEntry;
use crate::settings::{LIKED_SONGS_KEY, LibraryShelf as Filter, LibrarySort, SidePanel};
use crate::theme::{self, Icon, Palette};

const DEFAULT_ROW_HEIGHT: f32 = 60.0;
const COMPACT_ROW_HEIGHT: f32 = 32.0;

#[derive(Clone, Debug)]
pub(crate) struct Entry {
    image: Option<String>,
    grid_image: Option<String>,
    name: String,
    subtitle: String,
    grid_subtitle: String,
    page: Page,
    uri: String,
    round: bool,
    liked: bool,
    /// The account's own playlist: the one it may rename and delete.
    owned: bool,
    /// A playlist the account may drop songs on.
    editable: bool,
    playlist_index: Option<usize>,
    /// A folder row: its rootlist id, whether it is rolled up, and how
    /// many playlists it holds.
    folder: Option<(String, bool, usize)>,
    /// How deep inside folders the row sits, for the indent.
    depth: u8,
    added_at: Option<i64>,
    /// The key a row without a URI of its own is pinned by: a folder's
    /// library URI.
    pin_key: Option<String>,
}

impl Entry {
    /// What the row opens and plays; empty for Liked Songs and a folder.
    pub(crate) fn uri(&self) -> &str {
        &self.uri
    }

    pub(crate) fn ordering_key(&self) -> &str {
        if self.liked {
            LIKED_SONGS_KEY
        } else if let Some(key) = &self.pin_key {
            key
        } else {
            &self.uri
        }
    }
}

/// The context a library row plays, matching the cover play button and the
/// right-click menu. Liked Songs has no URI of its own and plays the
/// account's collection instead.
fn entry_play_uri(app: &App, entry: &Entry) -> Option<String> {
    if entry.liked {
        app.user
            .as_ref()
            .map(|user| crate::link::liked_songs_uri(&user.id))
    } else if entry.uri.is_empty() {
        None
    } else {
        Some(entry.uri.clone())
    }
}

fn entry_is_playing_context(entry: &Entry, context: Option<&str>) -> bool {
    if entry.liked {
        context.is_some_and(|context| context.ends_with(":collection"))
    } else {
        !entry.uri.is_empty() && context == Some(entry.uri.as_str())
    }
}

fn cover_play_button(
    app: &mut App,
    ui: &mut egui::Ui,
    entry: &Entry,
    index: usize,
    cover_rect: Rect,
    parent: &egui::Response,
    current_context: bool,
) -> bool {
    // A touch screen has no hover to show this control, so a tap on the
    // art opens the row like a tap anywhere else on it.
    if super::phone::touch_screen() {
        return false;
    }
    let Some(uri) = entry_play_uri(app, entry) else {
        return false;
    };
    // The control pauses only while this context is actually playing; a
    // paused one keeps the play glyph, but pressing it resumes in place
    // instead of restarting the context.
    let playing = current_context && app.believed_playing();
    let play = ui.interact(
        cover_rect,
        ui.id().with(("library-cover-play", index)),
        Sense::click(),
    );
    let play_hover = play.hovered();
    if play_hover || parent.hovered() {
        let radius = if entry.round {
            (cover_rect.width() / 2.0).min(127.0) as u8
        } else {
            6
        };
        ui.painter().rect_filled(
            cover_rect,
            CornerRadius::same(radius),
            egui::Color32::from_black_alpha(120),
        );
        let icon = if playing {
            Icon::PauseFilled
        } else {
            Icon::PlayFilled
        };
        let icon_size = (cover_rect.width() * 0.24).clamp(18.0, 26.0);
        icon.image(
            if play_hover {
                app.palette.accent
            } else {
                egui::Color32::WHITE
            },
            icon_size,
        )
        .paint_at(
            ui,
            Rect::from_center_size(
                cover_rect.center() + theme::play_glyph_offset(icon, icon_size),
                Vec2::splat(icon_size),
            ),
        );
    }
    if !play.clicked() {
        return false;
    }
    // The first click of a double click plays; the second must not play again.
    if !play.double_clicked() {
        if current_context {
            app.actions.push(Action::TogglePlay);
        } else {
            app.actions.push(Action::PlayContext {
                uri,
                offset_uri: None,
                offset_index: None,
            });
        }
    }
    true
}

fn grid_play_rect(cover_rect: Rect) -> Rect {
    let size = (cover_rect.width() * 0.3).clamp(32.0, 44.0);
    let inset = LIBRARY_ITEM_PADDING + size / 2.0;
    Rect::from_center_size(
        pos2(cover_rect.right() - inset, cover_rect.bottom() - inset),
        Vec2::splat(size),
    )
}

fn grid_pin_rect(cover_rect: Rect) -> Rect {
    Rect::from_center_size(cover_rect.left_top() + Vec2::splat(12.0), Vec2::splat(20.0))
}

fn grid_play_button(
    app: &mut App,
    ui: &mut egui::Ui,
    entry: &Entry,
    cover_rect: Rect,
    parent: &egui::Response,
    playing_here: bool,
) -> bool {
    let Some(uri) = entry_play_uri(app, entry) else {
        return false;
    };
    let rect = grid_play_rect(cover_rect);
    let size = rect.width();
    let button = ui.interact(rect, ui.id().with("library-grid-play"), Sense::click());
    let playing = playing_here && app.believed_playing();
    let label = if playing {
        // Translators: The play button on a Library card. {name} is the playlist, album, artist, or podcast.
        gettext(app.locale, "Pause {name}")
    } else {
        // Translators: The play button on a Library card. {name} is the playlist, album, artist, or podcast.
        gettext(app.locale, "Play {name}")
    }
    .replace("{name}", &entry.name);
    button.widget_info(|| {
        egui::WidgetInfo::labeled(egui::WidgetType::Button, ui.is_enabled(), label.clone())
    });
    if parent.hovered() || playing_here || button.has_focus() || super::phone::touch_screen() {
        let fill = if button.hovered() {
            app.palette.accent_hover
        } else {
            app.palette.accent
        };
        ui.painter().add(
            egui::epaint::Shadow {
                offset: [0, 4],
                blur: 12,
                spread: 0,
                color: egui::Color32::from_black_alpha(90),
            }
            .as_shape(rect, egui::CornerRadius::same(127)),
        );
        ui.painter().circle_filled(rect.center(), size / 2.0, fill);
        let icon = if playing {
            Icon::PauseFilled
        } else {
            Icon::PlayFilled
        };
        let icon_size = size * 0.42;
        icon.image(app.palette.on_accent, icon_size).paint_at(
            ui,
            Rect::from_center_size(
                rect.center() + theme::play_glyph_offset(icon, icon_size),
                Vec2::splat(icon_size),
            ),
        );
    }
    if !button.clicked() {
        return false;
    }
    // The second click of a double click plays nothing: either the first
    // played, or it opened a folder and this card slid under the pointer.
    if button.double_clicked() {
        return true;
    }
    if playing_here {
        app.actions.push(Action::TogglePlay);
    } else {
        app.actions.push(Action::PlayContext {
            uri,
            offset_uri: None,
            offset_index: None,
        });
    }
    true
}

fn finish_entry_interaction(
    app: &mut App,
    ui: &mut egui::Ui,
    response: &egui::Response,
    entry: &Entry,
    cover_took_click: bool,
    custom_order: bool,
    drop_allowed: bool,
) {
    // In paint mode a press paints what it lands on, and opens, plays,
    // drags or takes a drop of nothing; the menu stays.
    if app.painting().is_some() {
        let key = super::item_colour::paint_key(
            entry.folder.as_ref().map(|(id, _, _)| id.as_str()),
            entry.uri(),
        );
        if let Some(key) = key {
            super::item_colour::paint_hover(app, response);
            if response.clicked() {
                app.actions.push(Action::PaintItem {
                    middle: app.drawing_middle_library(),
                    key,
                });
            }
        }
        theme::focus_ring(ui, response);
        entry_menu(app, response, entry, custom_order, false);
        crate::autoscroll::row(ui, response);
        return;
    }
    if response.hovered()
        && let Some(image) = &entry.image
    {
        app.actions.push(Action::PrepareTint(image.clone()));
    }
    // A folder rides as its start marker, and only where folders can move.
    let drag_key = match &entry.folder {
        Some((id, _, _)) => tree_editable(app).then(|| crate::folders::start_marker(id, None)),
        None => (!entry.ordering_key().is_empty()).then(|| entry.ordering_key().to_string()),
    };
    if let Some(key) = drag_key
        && response.drag_started_by(egui::PointerButton::Primary)
    {
        egui::DragAndDrop::set_payload(
            ui.ctx(),
            DragEntry {
                uri: key,
                title: entry.name.clone(),
                image: entry.image.clone(),
            },
        );
    }
    if drop_allowed
        && (entry.liked || entry.editable)
        && egui::DragAndDrop::has_payload_of_type::<DragTrack>(ui.ctx())
        && let Some(track) = response.dnd_release_payload::<DragTrack>()
    {
        if entry.liked {
            app.actions.push(Action::SetSavedMany {
                uris: track
                    .items
                    .iter()
                    .map(|item| item.uri().to_string())
                    .collect(),
                saved: true,
            });
        } else if let Page::Playlist(id) = &entry.page {
            app.actions.push(Action::AddToPlaylist {
                playlist_id: id.clone(),
                playlist_name: entry.name.clone(),
                items: track.items.clone(),
            });
        }
    }
    theme::focus_ring(ui, response);
    // Opening a folder, or going back, moves other rows under the pointer:
    // the second click of a double click that lands on a row the first did
    // not touch neither opens nor plays it.
    let stray = (response.double_clicked() || response.triple_clicked())
        && ui.data(|data| data.get_temp::<egui::Id>(last_click_id())) != Some(response.id);
    if response.clicked() && !stray {
        ui.data_mut(|data| data.insert_temp(last_click_id(), response.id));
    }
    if response.clicked() && !cover_took_click && !stray {
        if let Some((folder_id, _, _)) = &entry.folder {
            app.actions
                .push(Action::EnterLibraryFolder(Some(folder_id.clone())));
        } else {
            app.actions.push(Action::Open(entry.page.clone()));
        }
    }
    if !app.settings.sidebar_grid
        && response.double_clicked()
        && entry.folder.is_none()
        && !cover_took_click
        && !stray
        && let Some(uri) = entry_play_uri(app, entry)
    {
        app.actions.push(Action::PlayContext {
            uri,
            offset_uri: None,
            offset_index: None,
        });
    }
    entry_menu(app, response, entry, custom_order, false);
    crate::autoscroll::row(ui, response);
}

/// Where the sidebar remembers the last row or Back button clicked, so
/// the second click of a double click knows whether it hit the same one.
fn last_click_id() -> egui::Id {
    egui::Id::new("sidebar-last-click")
}

/// The Library's Local Files row. It has no Spotify address, so it is
/// neither dragged, pinned nor played from the list; it opens its page.
fn local_files_entry(app: &App) -> Entry {
    let count = app.local_files.as_ref().map(|(_, uris)| uris.len() as u32);
    Entry {
        image: None,
        grid_image: None,
        name: gettext(app.locale, "Local Files").into_owned(),
        subtitle: count.map_or_else(
            || gettext(app.locale, "Playlist").into_owned(),
            |count| app.locale.liked_song_count(count),
        ),
        grid_subtitle: count.map_or_else(String::new, |count| app.locale.song_count(count)),
        page: Page::LocalFiles,
        uri: String::new(),
        round: false,
        liked: false,
        owned: false,
        editable: false,
        playlist_index: None,
        folder: None,
        depth: 0,
        added_at: None,
        // Arranged, dragged and moved by this key in the custom order.
        pin_key: Some(crate::library_tree::LOCAL_FILES_KEY.to_string()),
    }
}

fn liked_entry(app: &App) -> Entry {
    let subtitle = match app.library.liked.total {
        Some(total) => app.locale.liked_song_count(total),
        None => gettext(app.locale, "Playlist").into_owned(),
    };
    let grid_subtitle = app
        .library
        .liked
        .total
        .map_or_else(String::new, |total| app.locale.song_count(total));
    Entry {
        image: None,
        grid_image: None,
        name: gettext(app.locale, "Liked Songs").into_owned(),
        subtitle,
        grid_subtitle,
        page: Page::LikedSongs,
        uri: String::new(),
        round: false,
        liked: true,
        owned: false,
        editable: false,
        playlist_index: None,
        folder: None,
        depth: 0,
        added_at: None,
        pin_key: None,
    }
}

/// The Library's kinds, in the order the filters and the groups list them.
const SHELVES: [Filter; 4] = [
    Filter::Playlists,
    Filter::Albums,
    Filter::Artists,
    Filter::Podcasts,
];

/// The kinds ticked in the Library's filters, each one a checkbox. None
/// ticked lists every kind.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Shown(u8);

impl Default for Shown {
    fn default() -> Self {
        Self::only(Filter::Playlists)
    }
}

impl Shown {
    fn bit(shelf: Filter) -> u8 {
        1 << SHELVES
            .iter()
            .position(|held| *held == shelf)
            .unwrap_or_default()
    }

    fn only(shelf: Filter) -> Self {
        Self(Self::bit(shelf))
    }

    /// The kinds saved as ticked.
    fn of(ticked: &[Filter]) -> Self {
        Self(
            ticked
                .iter()
                .fold(0, |bits, shelf| bits | Self::bit(*shelf)),
        )
    }

    /// The kinds ticked, none when none is, as the settings keep them.
    fn ticked(self) -> Vec<Filter> {
        SHELVES
            .into_iter()
            .filter(|shelf| self.has(*shelf))
            .collect()
    }

    fn has(self, shelf: Filter) -> bool {
        self.0 & Self::bit(shelf) != 0
    }

    fn toggled(self, shelf: Filter) -> Self {
        Self(self.0 ^ Self::bit(shelf))
    }

    /// The kinds listed: those ticked, or all of them when none is.
    fn shelves(self) -> Vec<Filter> {
        let ticked: Vec<Filter> = SHELVES
            .into_iter()
            .filter(|shelf| self.has(*shelf))
            .collect();
        if ticked.is_empty() {
            SHELVES.to_vec()
        } else {
            ticked
        }
    }
}

/// The kinds the list holds now. A folder opened into lists only what it
/// holds, whatever else is ticked.
fn listed_shelves(app: &App, shown: Shown) -> Vec<Filter> {
    let shelves = shown.shelves();
    if shelves.contains(&Filter::Playlists)
        && !custom_order_for(app, &shelves)
        && entered_span(app).is_some()
    {
        vec![Filter::Playlists]
    } else {
        shelves
    }
}

/// The orders every kind in `shelves` can take, for a Library of several.
fn mixed_sorts(shelves: &[Filter]) -> Vec<LibrarySort> {
    [
        LibrarySort::RecentlyPlayed,
        LibrarySort::Name,
        LibrarySort::RecentlyAdded,
        LibrarySort::Local,
    ]
    .into_iter()
    .filter(|sort| shelves.iter().all(|shelf| sort.supports(*shelf)))
    .collect()
}

/// The order of a Library of several kinds: the one chosen for such a
/// Library while they can all take it, else recently played.
fn mixed_sort(app: &App, shelves: &[Filter]) -> LibrarySort {
    app.settings
        .library_mixed_sort
        .filter(|sort| mixed_sorts(shelves).contains(sort))
        .unwrap_or(LibrarySort::RecentlyPlayed)
}

/// What one kind adds to the list, and whether it is still on its way.
#[derive(Default)]
struct ShelfStatus {
    loading: bool,
    error: Option<String>,
    more: Option<Page>,
}

/// The Library's rows for the kinds in `shelves`, in order.
#[derive(Default)]
struct LibraryRows {
    entries: Vec<Entry>,
    /// Where each kind after the first begins, when the kinds are kept
    /// together.
    group_starts: Vec<usize>,
    loading: bool,
    error: Option<String>,
    more_pages: Vec<Page>,
}

/// Rows of one kind, or of several: kept together a kind at a time, each
/// in the shared order, or mixed in one list in it, flat.
fn library_rows(app: &App, shelves: &[Filter], needle: &str) -> LibraryRows {
    if custom_order_shown(app) {
        return custom_rows(app, shelves, needle);
    }
    let mut rows = LibraryRows::default();
    let mixed = shelves.len() > 1;
    let grouped = !mixed || app.settings.library_group_kinds;
    let sort_of = |shelf: Filter| {
        if mixed {
            mixed_sort(app, shelves)
        } else {
            selected_sort(app, shelf)
        }
    };
    for &shelf in shelves {
        let mut group = Vec::new();
        let status = shelf_rows(
            app,
            shelf,
            sort_of(shelf),
            needle,
            grouped,
            false,
            &mut group,
        );
        rows.loading |= status.loading;
        if rows.error.is_none() {
            rows.error = status.error;
        }
        rows.more_pages.extend(status.more);
        if grouped {
            order_entries(app, shelf, sort_of(shelf), &mut group);
            if !group.is_empty() && !rows.entries.is_empty() {
                rows.group_starts.push(rows.entries.len());
            }
        }
        rows.entries.extend(group);
    }
    if !grouped {
        order_entries(app, shelves[0], mixed_sort(app, shelves), &mut rows.entries);
    }
    rows
}

/// Sirensong custom order: the listener's own tree, holding every listed
/// kind at any depth, each folder open or rolled up as left. While a
/// filter leaves something out, a folder holding nothing listed stays off
/// the list; a search lists what matches flat. What the tree has not
/// placed yet waits at the top.
fn custom_rows(app: &App, shelves: &[Filter], needle: &str) -> LibraryRows {
    use crate::player::RootlistEntry;
    let mut rows = LibraryRows::default();
    let mut pool = Vec::new();
    for &shelf in shelves {
        let status = shelf_rows(
            app,
            shelf,
            LibrarySort::Library,
            needle,
            false,
            false,
            &mut pool,
        );
        rows.loading |= status.loading;
        if rows.error.is_none() {
            rows.error = status.error;
        }
        rows.more_pages.extend(status.more);
    }
    // The playlist rows leave these out inside an opened folder, where the
    // custom order may have put them.
    if entered_span(app).is_some() && shelves.contains(&Filter::Playlists) {
        let mut extra = vec![liked_entry(app)];
        if !app.local_sources().is_empty() {
            extra.push(local_files_entry(app));
        }
        for entry in extra {
            if !pool
                .iter()
                .any(|held| held.ordering_key() == entry.ordering_key())
            {
                pool.push(entry);
            }
        }
    }
    let order: Vec<String> = pool
        .iter()
        .map(|entry| entry.ordering_key().to_string())
        .collect();
    let mut by_key: std::collections::HashMap<String, Entry> = pool
        .into_iter()
        .map(|entry| (entry.ordering_key().to_string(), entry))
        .collect();
    let tree = app.shown_tree();
    let entered = entered_span(app);
    let span = match entered {
        Some((start, end)) => &tree[start + 1..end],
        None => tree,
    };
    if needle.is_empty() {
        let listed: std::collections::HashSet<&str> = by_key.keys().map(String::as_str).collect();
        let counts = folder_counts(span, |key| listed.contains(key));
        let totals = folder_counts(span, |_| true);
        let holdings = folder_holdings(tree);
        let filtering = shelves.len() < 4 || app.settings.library_by_you;
        let user_id = app.user_id().unwrap_or("");
        let mut depth = 0u8;
        let mut hidden_from: Option<u8> = None;
        let mut shown = Vec::new();
        for row in span {
            match row {
                RootlistEntry::FolderStart { id, name } => {
                    if hidden_from.is_none() {
                        let count = counts.get(id.as_str()).copied().unwrap_or(0);
                        let total = totals.get(id.as_str()).copied().unwrap_or(0);
                        // An empty folder stays in sight: it was just made.
                        if filtering && count == 0 && total > 0 {
                            hidden_from = Some(depth);
                        } else {
                            let collapsed =
                                app.settings.sidebar_grid || app.collapsed_folders.contains(id);
                            let (own_playlists, own_folders) =
                                holdings.get(id.as_str()).copied().unwrap_or_default();
                            shown.push(folder_entry(
                                app,
                                user_id,
                                id,
                                name,
                                (collapsed, count),
                                (own_playlists, own_folders),
                                depth,
                            ));
                            if collapsed {
                                hidden_from = Some(depth);
                            }
                        }
                    }
                    depth += 1;
                }
                RootlistEntry::FolderEnd => {
                    depth = depth.saturating_sub(1);
                    if hidden_from == Some(depth) {
                        hidden_from = None;
                    }
                }
                RootlistEntry::Playlist(key) => {
                    if let Some(mut entry) = by_key.remove(key)
                        && hidden_from.is_none()
                    {
                        entry.depth = depth;
                        shown.push(entry);
                    }
                }
            }
        }
        rows.entries = shown;
    } else {
        for row in span {
            if let RootlistEntry::Playlist(key) = row
                && let Some(mut entry) = by_key.remove(key)
            {
                entry.depth = 0;
                rows.entries.push(entry);
            }
        }
    }
    if entered.is_none() {
        // What the tree has not placed yet shows where it will land: a new
        // save on top, below a leading Liked Songs; a kind still arriving
        // at the end.
        let kinds = app
            .library_tree()
            .map(|tree| tree.kinds.clone())
            .unwrap_or_default();
        let (top, end): (Vec<Entry>, Vec<Entry>) = order
            .iter()
            .filter_map(|key| by_key.remove(key))
            .partition(|entry| kinds.contains(&crate::library_tree::kind_of(entry.ordering_key())));
        let at = usize::from(rows.entries.first().is_some_and(|entry| entry.liked));
        rows.entries.splice(at..at, top);
        rows.entries.extend(end);
    }
    rows
}

/// One thing on the Home map, in the order the Library lists it, held by
/// the last row before it that sits one `depth` higher.
pub(crate) struct MapRow {
    pub(crate) key: String,
    pub(crate) name: String,
    pub(crate) image: Option<String>,
    pub(crate) round: bool,
    /// What a click opens; a folder or a kind's branch has no page.
    pub(crate) page: Option<Page>,
    /// A folder's rootlist id.
    pub(crate) folder: Option<String>,
    /// A kind's own branch, while the map holds more than one kind.
    pub(crate) group: Option<Filter>,
    pub(crate) depth: u8,
    pub(crate) songs: Option<u32>,
    /// Songs dropped on it are added: Liked Songs, and the playlists the
    /// account may change.
    pub(crate) takes_songs: bool,
    /// The Library's own choices list it: a ticked kind, By You and the
    /// search. A folder or branch is listed while anything in it is.
    pub(crate) listed: bool,
    /// The Library's own row, for its menu; a kind's branch has none.
    pub(crate) entry: Option<Entry>,
    /// The search finds it, for the map to mark.
    pub(crate) matched: bool,
}

/// Whether a kind has anything to show without loading more.
fn shelf_loaded(app: &App, shelf: Filter) -> bool {
    match shelf {
        Filter::Playlists => true,
        Filter::Albums => !app.library.albums.items.is_empty(),
        Filter::Artists => !app.library.artists.items.is_empty(),
        Filter::Podcasts => !app.library.shows.items.is_empty(),
    }
}

/// The whole Library for the Home map, in the sidebar's order and with
/// every folder open: the kinds ticked, then any other kind already loaded,
/// each on a branch of its own. Ticked kinds kept together get a branch
/// each too, where more than one is ticked; mixed, they share the top in
/// one order.
pub(crate) fn map_rows(app: &App) -> Vec<MapRow> {
    map_rows_matching(app, &app.library.filter.trim().to_lowercase())
}

/// The map's rows, as [`map_rows`] gives them, with only what matches
/// `needle` (lowercase) when it isn't empty; empty, whatever the Library's
/// filter, for the Colors page.
pub(crate) fn map_rows_matching(app: &App, needle: &str) -> Vec<MapRow> {
    let locale = app.locale;
    let listed = Shown::of(&app.settings.library_kinds).shelves();
    let others: Vec<Filter> = SHELVES
        .into_iter()
        .filter(|shelf| !listed.contains(shelf) && shelf_loaded(app, *shelf))
        .collect();
    let mixed = listed.len() > 1 && !app.settings.library_group_kinds;
    let branches = listed.len() > 1;
    let mut rows = Vec::new();
    if custom_order_shown(app) {
        custom_map_rows(app, &listed, needle, &mut rows);
        return rows;
    }
    let block = |rows: &mut Vec<MapRow>,
                 shelves: &[Filter],
                 sort: LibrarySort,
                 ticked: bool,
                 branch: bool| {
        let start = rows.len();
        if branch {
            let shelf = shelves[0];
            rows.push(MapRow {
                key: format!("kind:{shelf:?}"),
                name: match shelf {
                    Filter::Playlists => gettext(locale, "Playlists"),
                    Filter::Albums => gettext(locale, "Albums"),
                    Filter::Artists => gettext(locale, "Artists"),
                    Filter::Podcasts => gettext(locale, "Podcasts"),
                }
                .into_owned(),
                image: None,
                round: false,
                page: None,
                folder: None,
                group: Some(shelf),
                depth: 0,
                songs: None,
                takes_songs: false,
                listed: false,
                entry: None,
                matched: false,
            });
        }
        map_block(app, shelves, sort, needle, ticked, u8::from(branch), rows);
        if branch {
            rows[start].listed = rows[start + 1..].iter().any(|row| row.listed);
        }
    };
    if mixed {
        block(&mut rows, &listed, mixed_sort(app, &listed), true, false);
    } else {
        // Kinds kept together share the order of a Library of several, as
        // the sidebar lists them.
        for &shelf in &listed {
            let sort = if branches {
                mixed_sort(app, &listed)
            } else {
                selected_sort(app, shelf)
            };
            block(&mut rows, &[shelf], sort, true, branches);
        }
    }
    for &shelf in &others {
        block(&mut rows, &[shelf], selected_sort(app, shelf), false, true);
    }
    rows
}

/// The map's rows of `shelves`, `base` levels down, ordered as the sidebar
/// orders them: a tree order as it is, any other with each folder taking
/// the place of the first row it holds.
fn map_block(
    app: &App,
    shelves: &[Filter],
    sort: LibrarySort,
    needle: &str,
    ticked: bool,
    base: u8,
    rows: &mut Vec<MapRow>,
) {
    let mut tree = Vec::new();
    for &shelf in shelves {
        shelf_rows(app, shelf, LibrarySort::Spotify, "", true, true, &mut tree);
    }
    if shelves == [Filter::Playlists] && matches!(sort, LibrarySort::Spotify | LibrarySort::Name) {
        order_entries(app, Filter::Playlists, sort, &mut tree);
    } else {
        let mut flat = Vec::new();
        for &shelf in shelves {
            shelf_rows(app, shelf, sort, "", false, true, &mut flat);
        }
        order_entries(app, shelves[0], sort, &mut flat);
        let ranks = first_ranks(flat.iter().map(Entry::ordering_key));
        let order = tree_order(&tree, |entry| {
            ranks
                .get(entry.ordering_key())
                .copied()
                .unwrap_or(usize::MAX)
        });
        permute(&mut tree, &order);
    }
    // The search matches as the sidebar's does, an album by its artists too.
    let found: Option<std::collections::HashSet<String>> = (!needle.is_empty()).then(|| {
        let mut found = Vec::new();
        for &shelf in shelves {
            shelf_rows(app, shelf, sort, needle, false, true, &mut found);
        }
        found
            .iter()
            .map(|entry| entry.ordering_key().to_string())
            .collect()
    });
    let start = rows.len();
    for entry in tree {
        let listed = ticked && map_listed(app, &entry, found.as_ref());
        let matched = map_matched(&entry, found.as_ref());
        rows.push(map_row(app, entry, listed, matched, base));
    }
    folders_listed(&mut rows[start..]);
}

/// Whether the Library's own choices list `entry`: By You, and the search
/// unless it marks what it finds instead.
fn map_listed(app: &App, entry: &Entry, found: Option<&std::collections::HashSet<String>>) -> bool {
    let found = found.filter(|_| !app.settings.home.map_highlight);
    !(app.settings.library_by_you && entry.playlist_index.is_some() && !entry.owned)
        && found.is_none_or(|found| found.contains(entry.ordering_key()))
}

/// Whether a search finds `entry`, for the map to mark it.
fn map_matched(entry: &Entry, found: Option<&std::collections::HashSet<String>>) -> bool {
    entry.folder.is_none() && found.is_some_and(|found| found.contains(entry.ordering_key()))
}

/// The map's row for the Library's `entry`, `base` levels down.
fn map_row(app: &App, entry: Entry, listed: bool, matched: bool, base: u8) -> MapRow {
    let songs = if entry.liked {
        app.library.liked.total
    } else {
        entry
            .playlist_index
            .and_then(|index| app.library.playlists.get()?.get(index))
            .map(crate::api::models::Playlist::track_total)
    };
    let page = entry.folder.is_none().then(|| entry.page.clone());
    MapRow {
        key: match (&entry.folder, &entry.page) {
            (Some((id, _, _)), _) => format!("folder:{id}"),
            (None, Page::LocalFiles) => "local-files".to_string(),
            _ => entry.ordering_key().to_string(),
        },
        takes_songs: entry.liked || entry.editable,
        folder: entry.folder.as_ref().map(|(id, _, _)| id.clone()),
        name: entry.name.clone(),
        image: entry.image.clone(),
        round: entry.round,
        page,
        group: None,
        depth: base + entry.depth,
        songs,
        listed,
        entry: Some(entry),
        matched,
    }
}

/// The map in Sirensong custom order: its own tree whole, every folder
/// open and every kind loaded in its place, as the listener arranged them.
/// What the ticked kinds, By You and the search leave out is not listed;
/// what the tree has not placed yet comes last.
fn custom_map_rows(app: &App, ticked: &[Filter], needle: &str, rows: &mut Vec<MapRow>) {
    use crate::player::RootlistEntry;
    let shelves: Vec<Filter> = SHELVES
        .into_iter()
        .filter(|shelf| ticked.contains(shelf) || shelf_loaded(app, *shelf))
        .collect();
    let mut pool = Vec::new();
    for &shelf in &shelves {
        shelf_rows(app, shelf, LibrarySort::Library, "", false, true, &mut pool);
    }
    let found: Option<std::collections::HashSet<String>> = (!needle.is_empty()).then(|| {
        let mut found = Vec::new();
        for &shelf in &shelves {
            shelf_rows(
                app,
                shelf,
                LibrarySort::Library,
                needle,
                false,
                true,
                &mut found,
            );
        }
        found
            .iter()
            .map(|entry| entry.ordering_key().to_string())
            .collect()
    });
    let order: Vec<String> = pool
        .iter()
        .map(|entry| entry.ordering_key().to_string())
        .collect();
    let mut by_key: std::collections::HashMap<String, Entry> = pool
        .into_iter()
        .map(|entry| (entry.ordering_key().to_string(), entry))
        .collect();
    let tree = app.shown_tree();
    let holdings = folder_holdings(tree);
    let user_id = app.user_id().unwrap_or("");
    let mut entries = Vec::new();
    let mut depth = 0u8;
    for row in tree {
        match row {
            RootlistEntry::FolderStart { id, name } => {
                let held = holdings.get(id.as_str()).copied().unwrap_or_default();
                entries.push(folder_entry(
                    app,
                    user_id,
                    id,
                    name,
                    (false, 0),
                    held,
                    depth,
                ));
                depth = depth.saturating_add(1);
            }
            RootlistEntry::FolderEnd => depth = depth.saturating_sub(1),
            RootlistEntry::Playlist(key) => {
                if let Some(mut entry) = by_key.remove(key) {
                    entry.depth = depth;
                    entries.push(entry);
                }
            }
        }
    }
    entries.extend(
        order
            .iter()
            .filter_map(|key| by_key.remove(key))
            .map(|mut entry| {
                entry.depth = 0;
                entry
            }),
    );
    let start = rows.len();
    for entry in entries {
        let kind = crate::library_tree::kind_of(entry.ordering_key());
        let listed = ticked.contains(&kind) && map_listed(app, &entry, found.as_ref());
        let matched = map_matched(&entry, found.as_ref());
        rows.push(map_row(app, entry, listed, matched, 0));
    }
    folders_listed(&mut rows[start..]);
}

/// A folder is listed while anything inside it is: walking back, each
/// depth remembers whether a listed row lay below it. An empty folder keeps
/// its own choice, so it shows wherever folders show.
fn folders_listed(rows: &mut [MapRow]) {
    let mut below = vec![false; 258];
    let mut any_below = vec![false; 258];
    for row in rows.iter_mut().rev() {
        let depth = usize::from(row.depth);
        if row.folder.is_some() {
            if any_below[depth + 1] {
                row.listed = below[depth + 1];
            }
            below[depth + 1..].iter_mut().for_each(|seen| *seen = false);
            any_below[depth + 1..].iter_mut().for_each(|seen| *seen = false);
        }
        if row.listed {
            below[..=depth].iter_mut().for_each(|seen| *seen = true);
        }
        any_below[..=depth].iter_mut().for_each(|seen| *seen = true);
    }
}

/// The order that puts each folder's rows by `rank`, a folder ranked by the
/// first of what it holds, keeping every row under its folder.
fn tree_order(entries: &[Entry], rank: impl Fn(&Entry) -> usize) -> Vec<usize> {
    let top = entries.len();
    let mut children: Vec<Vec<usize>> = vec![Vec::new(); top + 1];
    let mut open: Vec<(u8, usize)> = Vec::new();
    for (index, entry) in entries.iter().enumerate() {
        while open.last().is_some_and(|(depth, _)| *depth >= entry.depth) {
            open.pop();
        }
        children[open.last().map_or(top, |(_, folder)| *folder)].push(index);
        if entry.folder.is_some() {
            open.push((entry.depth, index));
        }
    }
    let mut best: Vec<usize> = entries.iter().map(rank).collect();
    best.push(usize::MAX);
    // Rows come after the folder that holds them, so walking back meets
    // every row before its folder.
    for index in (0..top).rev() {
        if let Some(first) = children[index].iter().map(|child| best[*child]).min() {
            best[index] = best[index].min(first);
        }
    }
    for list in &mut children {
        list.sort_by_key(|child| best[*child]);
    }
    let mut order = Vec::with_capacity(top);
    let mut stack: Vec<usize> = children[top].iter().rev().copied().collect();
    while let Some(index) = stack.pop() {
        order.push(index);
        stack.extend(children[index].iter().rev().copied());
    }
    order
}

/// Keeps a kind loading while its first page has not come, and, ordered
/// other than as Spotify lists it, until all of it has.
fn keep_shelf_loading(app: &mut App, shelf: Filter, sort: LibrarySort) {
    let (list, page) = match shelf {
        Filter::Playlists => return,
        Filter::Albums => (
            (
                app.library.albums.loading,
                app.library.albums.error.is_none(),
                app.library.albums.loaded_once,
                app.library.albums.can_load_more(),
            ),
            Page::Albums,
        ),
        Filter::Artists => (
            (
                app.library.artists.loading,
                app.library.artists.error.is_none(),
                app.library.artists.loaded_once,
                app.library.artists.can_load_more(),
            ),
            Page::Artists,
        ),
        Filter::Podcasts => (
            (
                app.library.shows.loading,
                app.library.shows.error.is_none(),
                app.library.shows.loaded_once,
                app.library.shows.can_load_more(),
            ),
            Page::Podcasts,
        ),
    };
    let (loading, ok, loaded_once, more) = list;
    if !loading && ok && (!loaded_once || (sort != LibrarySort::Library && more)) {
        app.actions.push(Action::LoadMore(page));
    }
}

/// The rows of one kind, unordered; playlists keep their folders where
/// `tree` lets them.
fn shelf_rows(
    app: &App,
    shelf: Filter,
    sort: LibrarySort,
    needle: &str,
    tree: bool,
    whole: bool,
    entries: &mut Vec<Entry>,
) -> ShelfStatus {
    let locale = app.locale;
    let art = EntryArt::of(app);
    let mut status = ShelfStatus::default();
    match shelf {
        Filter::Playlists => {
            playlist_rows_with(app, sort, needle, tree, whole, entries);
            match &app.library.playlists {
                Loadable::Loaded(_) => {}
                Loadable::Loading | Loadable::NotLoaded => status.loading = true,
                Loadable::Failed(message) => status.error = Some(message.clone()),
            }
        }
        Filter::Albums => {
            for saved in &app.library.albums.items {
                let album = &saved.album;
                if !needle.is_empty()
                    && !album.shown_name().to_lowercase().contains(needle)
                    && !album
                        .artists
                        .iter()
                        .any(|a| a.shown_name().to_lowercase().contains(needle))
                {
                    continue;
                }
                let artists = album.shown_artist_names();
                entries.push(Entry {
                    image: album.shown_image(art.row),
                    grid_image: album.shown_image(art.grid),
                    name: album.shown_name().into_owned(),
                    subtitle: format!("{} • {artists}", app.album_kind_label(album)),
                    grid_subtitle: artists,
                    page: Page::Album(album.id.clone()),
                    uri: album.uri.clone(),
                    round: false,
                    liked: false,
                    owned: false,
                    editable: false,
                    playlist_index: None,
                    folder: None,
                    depth: 0,
                    added_at: saved_time(saved.added_at.as_deref()),
                    pin_key: None,
                });
            }
            status.loading = app.library.albums.loading && app.library.albums.items.is_empty();
            status.error = app.library.albums.error.clone();
            if app.library.albums.error.is_none() && app.library.albums.can_load_more() {
                status.more = Some(Page::Albums);
            }
        }
        Filter::Artists => {
            for artist in &app.library.artists.items {
                if !needle.is_empty() && !artist.shown_name().to_lowercase().contains(needle) {
                    continue;
                }
                entries.push(Entry {
                    image: artist.shown_image(art.row),
                    grid_image: artist.shown_image(art.grid),
                    name: artist.shown_name().into_owned(),
                    subtitle: gettext(locale, "Artist").into_owned(),
                    grid_subtitle: String::new(),
                    page: Page::Artist(artist.id.clone()),
                    uri: artist.uri.clone(),
                    round: true,
                    liked: false,
                    owned: false,
                    editable: false,
                    playlist_index: None,
                    folder: None,
                    depth: 0,
                    added_at: None,
                    pin_key: None,
                });
            }
            status.loading = app.library.artists.loading && app.library.artists.items.is_empty();
            status.error = app.library.artists.error.clone();
            if app.library.artists.error.is_none() && app.library.artists.can_load_more() {
                status.more = Some(Page::Artists);
            }
        }
        Filter::Podcasts => {
            for saved in &app.library.shows.items {
                let show = &saved.show;
                // Audiobooks arrive as shows, but librespot can't play them.
                if app.audiobook_shows.contains(&show.uri) {
                    continue;
                }
                if !needle.is_empty() && !show.shown_name().to_lowercase().contains(needle) {
                    continue;
                }
                entries.push(Entry {
                    image: show.shown_image(art.row),
                    grid_image: show.shown_image(art.grid),
                    name: show.shown_name().into_owned(),
                    // Translators: {publisher} is the podcast's publisher.
                    subtitle: gettext(locale, "Podcast • {publisher}")
                        .replace("{publisher}", &show.shown_publisher()),
                    grid_subtitle: show.shown_publisher().into_owned(),
                    page: Page::Show(show.id.clone()),
                    uri: show.uri.clone(),
                    round: false,
                    liked: false,
                    owned: false,
                    editable: false,
                    playlist_index: None,
                    folder: None,
                    depth: 0,
                    added_at: saved_time(saved.added_at.as_deref()),
                    pin_key: None,
                });
            }
            status.loading = app.library.shows.loading && app.library.shows.items.is_empty();
            status.error = app.library.shows.error.clone();
            if app.library.shows.error.is_none() && app.library.shows.can_load_more() {
                status.more = Some(Page::Podcasts);
            }
        }
    }
    status
}

pub(crate) fn selected_sort(app: &App, shelf: Filter) -> LibrarySort {
    if let Some(sort) = app.settings.library_sort.get(&shelf).copied()
        && sort.supports(shelf)
    {
        return sort;
    }
    if shelf != Filter::Playlists {
        LibrarySort::Library
    } else if !app.settings.sidebar_order.is_empty() {
        LibrarySort::Local
    } else if app
        .rootlist
        .iter()
        .any(|row| matches!(row, crate::player::RootlistEntry::FolderStart { .. }))
    {
        LibrarySort::Spotify
    } else {
        LibrarySort::RecentlyPlayed
    }
}

/// What each order is called.
fn sort_label(locale: Locale, sort: LibrarySort) -> std::borrow::Cow<'static, str> {
    match sort {
        LibrarySort::Library => gettext(locale, "Library order"),
        LibrarySort::RecentlyPlayed => gettext(locale, "Recently played"),
        LibrarySort::Name => gettext(locale, "Name"),
        LibrarySort::RecentlyAdded => gettext(locale, "Recently added"),
        // Translators: The Library order the listener arranges in Sirensong, in folders of their own.
        LibrarySort::Local => gettext(locale, "Sirensong custom order"),
        LibrarySort::Spotify => gettext(locale, "Spotify custom order"),
    }
}

/// The icon an order shows in a sidebar too narrow for its name.
fn sort_icon(sort: LibrarySort) -> Icon {
    match sort {
        LibrarySort::Library => Icon::SortOneTwo,
        LibrarySort::RecentlyPlayed => Icon::Clock,
        LibrarySort::Name => Icon::LetterA,
        LibrarySort::RecentlyAdded => Icon::ClockPlus,
        LibrarySort::Local => Icon::Brush,
        LibrarySort::Spotify => Icon::Wifi,
    }
}

/// The icon a kind of the Library shows in a sidebar too narrow for its name.
fn kind_icon(kind: Filter) -> Icon {
    match kind {
        Filter::Playlists => Icon::ListVideo,
        Filter::Albums => Icon::Disc,
        Filter::Artists => Icon::MicVocal,
        Filter::Podcasts => Icon::Mic,
    }
}

/// The button that opens the order menu: the order's icon and name, or its
/// icon alone in a narrow sidebar, with the name kept as its tooltip and the
/// name screen readers say.
fn sort_button(app: &App, ui: &mut egui::Ui, selected: LibrarySort, icons: bool) -> egui::Response {
    let palette = app.palette;
    let label = sort_label(app.locale, selected);
    let icon = sort_icon(selected).image(palette.text, 15.0);
    let chevron = Icon::ChevronDown.image(palette.text, 15.0);
    let button = if icons {
        egui::Button::new((icon, chevron))
    } else {
        egui::Button::new((
            icon,
            egui::RichText::new(label.as_ref()).font(theme::medium(13.0)),
            chevron,
        ))
        .wrap()
    };
    let response = ui.add(
        button
            .fill(palette.surface)
            .corner_radius(12)
            .min_size(vec2(0.0, 28.0)),
    );
    if !icons {
        return response;
    }
    response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::WidgetType::Button, ui.is_enabled(), &*label)
    });
    response.on_hover_text(label.as_ref())
}

/// Offer only the sort modes supported by this shelf and queue the selected change.
/// The Library's sort, the same choice as above its list, for the map's
/// own bar: the tree lays folders out in its order.
pub(super) fn sort_choice(app: &mut App, ui: &mut egui::Ui, icons: bool) {
    let shelves = listed_shelves(app, Shown::of(&app.settings.library_kinds));
    if shelves.len() > 1 {
        let sort = mixed_sort(app, &shelves);
        mixed_sort_menu(app, ui, &shelves, sort, icons);
    } else {
        let sort = selected_sort(app, shelves[0]);
        sort_menu(app, ui, shelves[0], sort, icons);
    }
}

fn sort_menu(app: &mut App, ui: &mut egui::Ui, shelf: Filter, selected: LibrarySort, icons: bool) {
    let locale = app.locale;
    let labels = [
        LibrarySort::Library,
        LibrarySort::RecentlyPlayed,
        LibrarySort::Name,
        LibrarySort::RecentlyAdded,
        LibrarySort::Local,
        LibrarySort::Spotify,
    ]
    .map(|sort| (sort, sort_label(locale, sort)));
    let response = sort_button(app, ui, selected, icons);
    egui::Popup::menu(&response)
        .frame(super::widgets::menu_frame(&app.palette))
        .show(|ui| {
            let width = labels
                .iter()
                .map(|(_, label)| {
                    ui.painter()
                        .layout_no_wrap(label.to_string(), theme::regular(13.5), app.palette.text)
                        .size()
                        .x
                })
                .fold(140.0_f32, f32::max)
                + 52.0;
            ui.set_width(width.min(ui.ctx().content_rect().width() - 24.0));
            for (sort, label) in &labels {
                if !sort.supports(shelf)
                    || (*sort == LibrarySort::Library && shelf == Filter::Playlists)
                {
                    continue;
                }
                if super::widgets::menu_item(
                    ui,
                    &app.palette,
                    (*sort == selected).then_some(Icon::Check),
                    label,
                ) {
                    app.actions
                        .push(Action::SetLibrarySort { shelf, sort: *sort });
                }
            }
        });
}

/// The order menu of a Library of several kinds: the orders they all
/// take, then whether to keep each kind together or mix them.
fn mixed_sort_menu(
    app: &mut App,
    ui: &mut egui::Ui,
    shelves: &[Filter],
    selected: LibrarySort,
    icons: bool,
) {
    let locale = app.locale;
    let label = |sort: LibrarySort| sort_label(locale, sort);
    let grouped = app.settings.library_group_kinds;
    let response = sort_button(app, ui, selected, icons);
    egui::Popup::menu(&response)
        .frame(super::widgets::menu_frame(&app.palette))
        .show(|ui| {
            // Translators: Library order menu, when it lists more than one kind: keep playlists, albums, artists and podcasts each together.
            let group = gettext(locale, "Group by kind");
            // Translators: Library order menu, when it lists more than one kind: list playlists, albums, artists and podcasts in one list.
            let mix = gettext(locale, "Mix together");
            let sorts = mixed_sorts(shelves);
            let width = sorts
                .iter()
                .map(|sort| label(*sort))
                .chain([group.clone(), mix.clone()])
                .map(|label| {
                    ui.painter()
                        .layout_no_wrap(label.to_string(), theme::regular(13.5), app.palette.text)
                        .size()
                        .x
                })
                .fold(140.0_f32, f32::max)
                + 52.0;
            ui.set_width(width.min(ui.ctx().content_rect().width() - 24.0));
            for sort in sorts {
                if super::widgets::menu_item(
                    ui,
                    &app.palette,
                    (sort == selected).then_some(Icon::Check),
                    &label(sort),
                ) {
                    app.actions.push(Action::SetLibraryMixedSort(sort));
                }
            }
            ui.separator();
            for (keep, text) in [(true, &group), (false, &mix)] {
                if super::widgets::menu_item(
                    ui,
                    &app.palette,
                    (keep == grouped).then_some(Icon::Check),
                    text,
                ) {
                    app.actions.push(Action::SetLibraryGroupKinds(keep));
                }
            }
        });
}

/// The hairline above the first row of each kind after the first.
fn group_line(ui: &egui::Ui, palette: &Palette, x: egui::Rangef, y: f32) {
    ui.painter()
        .hline(x.shrink(6.0), y, egui::Stroke::new(0.5, palette.outline));
}

fn saved_time(value: Option<&str>) -> Option<i64> {
    value
        .and_then(|text| text.parse::<jiff::Timestamp>().ok())
        .map(|time| time.as_millisecond())
}

/// Build the ranks once per frame, keeping the first occurrence just as
/// `position` did. Searching the whole order from a sort comparator makes
/// scrolling a large library quadratic even when only visible rows are drawn.
fn first_ranks<'a>(
    keys: impl Iterator<Item = &'a str>,
) -> std::collections::HashMap<&'a str, usize> {
    let mut ranks = std::collections::HashMap::new();
    for (rank, key) in keys.enumerate() {
        ranks.entry(key).or_insert(rank);
    }
    ranks
}

/// Applies the selected library order, then places pins first in their saved
/// order. New playlists precede a saved local arrangement, and pinned playlists
/// are shown at the top level rather than inside their folders.
fn order_entries(app: &App, shelf: Filter, sort: LibrarySort, entries: &mut [Entry]) {
    match sort {
        LibrarySort::Name => {
            // Each row sorts under the folders that hold it: its key is the
            // path of names down to it, so a folder's rows follow the folder
            // in name order and the folders sort among their siblings.
            let mut folders: Vec<(String, String)> = Vec::new();
            let paths: Vec<Vec<(String, String)>> = entries
                .iter()
                .map(|entry| {
                    folders.truncate(entry.depth as usize);
                    let key = (
                        entry.name.to_lowercase(),
                        match &entry.folder {
                            Some((id, _, _)) => id.clone(),
                            None => entry.uri.clone(),
                        },
                    );
                    let mut path = folders.clone();
                    path.push(key.clone());
                    if entry.folder.is_some() {
                        folders.push(key);
                    }
                    path
                })
                .collect();
            let mut order: Vec<usize> = (0..entries.len()).collect();
            order.sort_by(|a, b| paths[*a].cmp(&paths[*b]));
            permute(entries, &order);
        }
        LibrarySort::RecentlyPlayed => {
            let ranks = first_ranks(app.recent_contexts.iter().map(String::as_str));
            let liked_uri = app.user_id().map(crate::link::liked_songs_uri);
            entries.sort_by_cached_key(|entry| {
                let key = if entry.liked {
                    liked_uri.as_deref()
                } else {
                    Some(entry.uri.as_str())
                };
                key.and_then(|key| ranks.get(key))
                    .copied()
                    .unwrap_or(usize::MAX)
            });
        }
        LibrarySort::RecentlyAdded => entries
            .sort_by_key(|entry| (entry.added_at.is_none(), std::cmp::Reverse(entry.added_at))),
        LibrarySort::Local => {
            let tree = app
                .library_tree()
                .map_or(&[][..], |tree| tree.rows.as_slice());
            let ranks = first_ranks(tree.iter().filter_map(|row| match row {
                crate::player::RootlistEntry::Playlist(key) => Some(key.as_str()),
                _ => None,
            }));
            entries.sort_by_cached_key(|entry| match ranks.get(entry.ordering_key()) {
                Some(&rank) => (1, rank),
                None => (0, entry.playlist_index.unwrap_or(0)),
            });
        }
        LibrarySort::Spotify if !entries.iter().any(|entry| entry.folder.is_some()) => {
            let ranks = first_ranks(app.rootlist.iter().filter_map(|row| match row {
                crate::player::RootlistEntry::Playlist(uri) => Some(uri.as_str()),
                _ => None,
            }));
            // Spotify's custom order puts Liked Songs ahead of the playlist
            // tree, after the pins.
            entries.sort_by_cached_key(|entry| {
                (
                    !entry.liked,
                    entry.page != Page::LocalFiles,
                    ranks.get(entry.uri.as_str()).copied().unwrap_or(usize::MAX),
                )
            });
        }
        LibrarySort::Spotify => {
            entries.sort_by_key(|entry| (!entry.liked, entry.page != Page::LocalFiles));
        }
        LibrarySort::Library => {}
    }
    let pins = if pins_apply(shelf, sort) {
        app.library_pins()
    } else {
        Vec::new()
    };
    let ranks = first_ranks(pins.iter().map(String::as_str));
    // A pinned folder takes what it holds up with it: the rows after it
    // that sit deeper share its rank.
    let mut block: Option<(u8, usize)> = None;
    let mut order = Vec::with_capacity(entries.len());
    for entry in entries.iter() {
        if let Some((depth, rank)) = block
            && entry.depth > depth
        {
            order.push(rank);
            continue;
        }
        block = None;
        let rank = ranks
            .get(entry.ordering_key())
            .copied()
            .unwrap_or(usize::MAX);
        if entry.folder.is_some() && rank != usize::MAX {
            block = Some((entry.depth, rank));
        }
        order.push(rank);
    }
    sort_by_ranks(entries, &order);
    if shelf == Filter::Playlists {
        for entry in entries {
            if entry.folder.is_none() && ranks.contains_key(entry.ordering_key()) {
                entry.depth = 0;
            }
        }
    }
}

/// Puts `entries[order[i]]` at position `i`.
fn permute<T>(entries: &mut [T], order: &[usize]) {
    let mut place: Vec<usize> = vec![0; order.len()];
    for (to, &from) in order.iter().enumerate() {
        place[from] = to;
    }
    for start in 0..entries.len() {
        while place[start] != start {
            let to = place[start];
            entries.swap(start, to);
            place.swap(start, to);
        }
    }
}

/// Puts `entries` in the order of `ranks`, keeping equals in their order.
fn sort_by_ranks<T>(entries: &mut [T], ranks: &[usize]) {
    let mut order: Vec<usize> = (0..entries.len()).collect();
    order.sort_by_key(|&index| ranks[index]);
    permute(entries, &order);
}

/// Pins show only in Spotify's order, where they are the account's own and
/// Spotify's rules hold. Sirensong custom order needs none: anything can
/// be put at the top. Sorted by name or date, nothing is lifted.
fn pins_apply(shelf: Filter, sort: LibrarySort) -> bool {
    shelf == Filter::Playlists && sort == LibrarySort::Spotify
}

/// Whether `shelves`, as ticked, are listed in Sirensong custom order.
fn custom_order_for(app: &App, shelves: &[Filter]) -> bool {
    match shelves {
        [shelf] => selected_sort(app, *shelf) == LibrarySort::Local,
        _ => mixed_sort(app, shelves) == LibrarySort::Local,
    }
}

/// Whether the sidebar lists the Library in Sirensong custom order, its own
/// tree, where a drag or a folder edit changes this computer's arrangement.
pub(crate) fn custom_order_shown(app: &App) -> bool {
    custom_order_for(app, &Shown::of(&app.settings.library_kinds).shelves())
}

/// Folders can be changed: always in the custom order, and in Spotify's
/// once its tree is read over the session.
fn tree_editable(app: &App) -> bool {
    custom_order_shown(app) || app.folders_editable()
}

/// The action that makes a folder edit on the tree the sidebar shows.
pub(crate) fn tree_action(app: &App, edit: FolderEdit) -> Action {
    if custom_order_shown(app) {
        Action::EditLibraryTree(edit)
    } else {
        Action::EditFolders(edit)
    }
}

/// Whether the sidebar's current order shows pins.
fn pins_apply_here(app: &App) -> bool {
    let shelves = listed_shelves(app, Shown::of(&app.settings.library_kinds));
    matches!(shelves.as_slice(), [shelf] if pins_apply(*shelf, selected_sort(app, *shelf)))
}

/// The pins the sidebar shows in the order it shows now.
fn shown_pins(app: &App) -> Vec<String> {
    if pins_apply_here(app) {
        app.library_pins()
    } else {
        Vec::new()
    }
}

/// How many rows at the top belong to pins, a pinned folder's rows with it.
fn pinned_rows(entries: &[Entry], pins: &[String]) -> usize {
    let mut block: Option<u8> = None;
    let mut count = 0;
    for entry in entries {
        if block.is_some_and(|depth| entry.depth > depth) {
            count += 1;
            continue;
        }
        block = None;
        if !pins.iter().any(|key| key == entry.ordering_key()) {
            break;
        }
        if entry.folder.is_some() {
            block = Some(entry.depth);
        }
        count += 1;
    }
    count
}

/// The id the Library's panel is drawn under while it shows the map.
pub(super) const MAP_PANEL: &str = "sidebar-map";
/// The id it is drawn under while it holds a page in place of the Library.
pub(crate) const PAGE_PANEL: &str = "sidebar-page";

pub fn show(app: &mut App, ui: &mut egui::Ui) {
    let palette = app.palette;
    let expanded_art = has_expanded_art(app);
    let map = app.sidebar_map_shown();
    let page = app.library_pane_page().is_some();
    let floating_art = app.settings.sidebar_grid && !map && !page && expanded_art;
    // The map and a page take a panel of their own each, wider, with a width
    // of its own.
    let (id, widest, chosen) = if page {
        (PAGE_PANEL, 1400.0, app.settings.sidebar_page_width)
    } else if map {
        (MAP_PANEL, 1400.0, app.settings.sidebar_map_width)
    } else {
        (SidePanel::Library.id(), 600.0, app.settings.sidebar_width)
    };
    let beside = super::room_for_later_panels(app, SidePanel::Library);
    let fit = super::yielding_panel(
        ui.ctx(),
        id,
        super::sidebar_min_width(app)..=widest,
        chosen,
        ui.available_width() - super::PAGE_MIN_WIDTH - beside,
    );
    let panel = super::side_panel_at(app, SidePanel::Library)
        .resizable(true)
        .default_size(chosen)
        .size_range(fit.range.clone())
        .show_separator_line(false)
        // A held page's wash fades into the colour pages stand on.
        .frame(
            Frame::new()
                .fill(if page { palette.window } else { palette.panel })
                .inner_margin(Margin {
                    // SIDEBAR_MARGIN_X counts these two.
                    left: 12,
                    right: 8,
                    // The pane's row stands level with the other panes'
                    // rows, which have no margin over them; a phone's
                    // Library has no row.
                    top: if page || !app.phone { 0 } else { 4 },
                    bottom: if expanded_art { 0 } else { 8 },
                }),
        );
    let response = panel.show(ui, |ui| {
        let art_rect = expanded_art.then(|| expanded_art_rect(ui));
        if let Some(rect) = art_rect.filter(|_| !floating_art) {
            reserve_expanded_art(ui, rect);
        }
        if page {
            held_page(app, ui);
        } else {
            // The Library in its own pane: a press there makes it the pane
            // in use, and what it opens opens in it.
            let rect = ui.max_rect();
            if ui.input(|input| {
                input.pointer.any_pressed()
                    && input
                        .pointer
                        .interact_pos()
                        .is_some_and(|at| rect.contains(at))
            }) {
                app.library_pane_keys = true;
                app.extra_pane_keys = None;
            }
            app.pane_rects.push((crate::model::Pane::Library, rect));
            // The same row as over a page held here, its arrows in the
            // same places (round 181).
            if !app.phone {
                ui.add_space(4.0);
                pane_row(app, ui, true);
                ui.add_space(4.0);
            }
            let before = app.actions.len();
            contents(app, ui, art_rect.filter(|_| floating_art));
            app.open_from_the_library(before);
        }
        if let Some(rect) = art_rect {
            if floating_art {
                paint_grid_art_mask(app, ui, rect);
            }
            paint_expanded_art(app, ui, rect);
        }
    });
    let width = response.response.rect.width();
    if (width - chosen).abs() > 1.0 && super::panel_width_chosen(ui.ctx(), id, &fit) {
        if page {
            app.settings.sidebar_page_width = width;
        } else if map {
            app.settings.sidebar_map_width = width;
        } else {
            app.settings.sidebar_width = width;
        }
        app.actions.push(Action::SettingsChanged);
    }
}

/// The Library in the middle of the window, as rows, cards or the map.
pub(super) fn in_the_middle(app: &mut App, ui: &mut egui::Ui) {
    Frame::new()
        .inner_margin(Margin {
            left: 12,
            right: 8,
            // Under pane 1's row, as at the side; a phone's has none.
            top: if app.phone { 12 } else { 0 },
            bottom: 8,
        })
        .show(ui, |ui| {
            ui.set_min_size(ui.available_size());
            app.in_middle_library(|app| contents(app, ui, None));
        });
}

/// What a press in a pane's row asks of that pane.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Nav {
    Back,
    Refresh,
    Forward,
}

/// Back, Refresh and Forward over a pane, `size` the icons, in that order
/// and always there, over a page and over the Library alike: each is greyed,
/// with the reason under the pointer, where there is nothing to do, so none
/// of them moves as the pane's history comes and goes or its page changes
/// (round 181). `refresh` is None over a page not read from Spotify, else
/// whether Refresh can be pressed and its name. Gives what was pressed, for
/// the caller to send to its pane.
pub(super) fn nav_buttons(
    ui: &mut egui::Ui,
    palette: &theme::Palette,
    locale: crate::i18n::Locale,
    size: f32,
    back: bool,
    refresh: Option<(bool, String)>,
    forward: bool,
) -> Option<Nav> {
    let (refreshable, refresh_label, refresh_reason) = match refresh {
        Some((enabled, label)) => (enabled, label.clone(), label),
        None => (
            false,
            gettext(locale, "Refresh (F5)").into_owned(),
            // Translators: Under the pointer on a greyed Refresh button over a pane: its page is not read from Spotify, so there is nothing to read again.
            gettext(locale, "Nothing to refresh here").into_owned(),
        ),
    };
    let mut pressed = None;
    for (icon, enabled, label, reason, nav) in [
        (
            Icon::ChevronLeft,
            back,
            gettext(locale, "Back").into_owned(),
            // Translators: Under the pointer on a greyed Back button over a pane: that pane has no earlier page.
            gettext(locale, "Nothing to go back to").into_owned(),
            Nav::Back,
        ),
        (
            Icon::Refresh,
            refreshable,
            refresh_label,
            refresh_reason,
            Nav::Refresh,
        ),
        (
            Icon::ChevronRight,
            forward,
            gettext(locale, "Forward").into_owned(),
            // Translators: Under the pointer on a greyed Forward button over a pane: that pane has no later page.
            gettext(locale, "Nothing to go forward to").into_owned(),
            Nav::Forward,
        ),
    ] {
        let clicked = ui
            .add_enabled_ui(enabled, |ui| {
                theme::icon_button(
                    ui,
                    icon,
                    size,
                    if enabled {
                        palette.secondary
                    } else {
                        palette.dim
                    },
                    palette.text,
                    &label,
                )
                .on_disabled_hover_text(reason.as_str())
                .clicked()
            })
            .inner;
        if clicked {
            pressed = Some(nav);
        }
    }
    pressed
}

/// The page the pane holds in place of the Library, under its row.
fn held_page(app: &mut App, ui: &mut egui::Ui) {
    ui.add_space(4.0);
    pane_row(app, ui, true);
    ui.add_space(4.0);
    // The page has margins of its own, so it takes the panel's whole width.
    let mut rest = ui.available_rect_before_wrap();
    rest.min.x -= 12.0;
    rest.max.x += 8.0;
    let mut child = ui.new_child(egui::UiBuilder::new().id_salt("held-page").max_rect(rest));
    child.set_clip_rect(rest.intersect(ui.clip_rect()));
    app.with_library_page(|app| super::page_view(app, &mut child));
    ui.advance_cursor_after_rect(ui.available_rect_before_wrap());
}

/// The row over either pane, over a page and over the Library alike (round
/// 181): back, Refresh and forward at its left, always in the same places,
/// greyed where there is nothing to do; at its right the two panes changing
/// places and, over a page, the Library, which stands there so it never
/// pushes the arrows along. Pane 2's, the one beside the middle (`second`),
/// can also be hidden.
pub(super) fn pane_row(app: &mut App, ui: &mut egui::Ui, second: bool) {
    let palette = app.palette;
    let locale = app.locale;
    // The page under the row; None for the Library.
    let page = if second {
        app.library_pane_page().cloned()
    } else {
        Some(app.page().clone()).filter(|page| *page != Page::Library)
    };
    let library = page.is_none();
    ui.horizontal(|ui| {
        ui.add_space(6.0);
        ui.spacing_mut().item_spacing.x = 2.0;
        let button = |ui: &mut egui::Ui, icon, label: &str| {
            theme::icon_button(
                ui,
                icon,
                HEADER_ICON,
                palette.secondary,
                palette.text,
                label,
            )
            .clicked()
        };
        // The Library at the side is no page of a pane's history: there is
        // nowhere to go from it.
        let (back, forward) = if second {
            app.in_library_pane(|app| (app.can_go_back(), app.can_go_forward()))
                .unwrap_or_default()
        } else {
            (app.can_go_back(), app.can_go_forward())
        };
        let shown = page.clone().unwrap_or(Page::Library);
        let refresh = App::page_can_refresh(&shown)
            .then(|| super::refresh_button_state(app, &shown));
        if let Some(nav) = nav_buttons(ui, &palette, locale, HEADER_ICON, back, refresh, forward)
        {
            let action = match nav {
                Nav::Back => Action::Back,
                Nav::Forward => Action::Forward,
                Nav::Refresh => Action::Reload(shown),
            };
            app.actions.push(if second && !library {
                Action::InLibraryPane(Box::new(action))
            } else {
                action
            });
        }
        let arrows_end = ui.min_rect().right();
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            // A phone's panes are never hidden.
            if second
                && !cfg!(target_os = "android")
                && button(
                    ui,
                    Icon::PanelLeft,
                    super::keys::platform_shortcut(
                        &gettext(locale, "Hide pane 2 (Ctrl+B)"),
                        &gettext(locale, "Hide pane 2 (Cmd+B)"),
                    ),
                )
            {
                app.actions.push(Action::ToggleSidebar);
            }
            if !second && library {
                // Translators: Button in the Library while it stands in the middle of the window: it goes back to the pane at the side.
                let back = gettext(locale, "Put the Library back at the side");
                if button(ui, Icon::ArrowLeftRight, &back) {
                    app.actions.push(Action::SwapLibraryPage);
                }
            } else if (second || app.library_pane_shown())
                && button(
                    ui,
                    Icon::ArrowLeftRight,
                    // Translators: Button over a page in either pane: the pages in pane 1 and pane 2 change places.
                    &gettext(locale, "Swap the panes"),
                )
            {
                app.actions.push(Action::SwapLibraryPage);
            }
            if !library {
                let label = if second {
                    // Translators: Button over a page shown in pane 2: shows the Library there again.
                    gettext(locale, "Back to the Library")
                } else {
                    // Translators: Button over a page shown in pane 1: shows the Library there.
                    gettext(locale, "Show the Library here")
                };
                if button(ui, Icon::Library, &label) {
                    app.actions.push(if second {
                        Action::LeaveLibraryPage
                    } else {
                        Action::Open(Page::Library)
                    });
                }
            }
            // The room left between the arrows and these buttons, for the
            // side panel's grip (round 181).
            if second {
                let free = egui::Rangef::new(arrows_end, ui.min_rect().left());
                let pass = ui.ctx().cumulative_pass_nr();
                ui.ctx()
                    .data_mut(|data| data.insert_temp(egui::Id::new(ROW_FREE_ID), (pass, free)));
            }
        });
    });
}

/// Where the side pane's row keeps the room between its arrows and its
/// buttons at the right.
const ROW_FREE_ID: &str = "side-pane-row-free";

/// The room across between the side pane's arrows and its buttons at the
/// right, as its row stood in this frame or the last: where the panel's
/// grip can stand clear of both.
pub(super) fn side_row_free(ctx: &egui::Context) -> Option<egui::Rangef> {
    let (pass, free) =
        ctx.data(|data| data.get_temp::<(u64, egui::Rangef)>(egui::Id::new(ROW_FREE_ID)))?;
    (ctx.cumulative_pass_nr().saturating_sub(pass) <= 1).then_some(free)
}

fn expanded_art_rect(ui: &egui::Ui) -> Rect {
    let side = expanded_art_side(ui);
    Rect::from_min_size(
        pos2(
            ui.max_rect().left(),
            ui.max_rect().bottom() - EXPANDED_ART_GAP - side,
        ),
        Vec2::splat(side),
    )
}

fn reserve_expanded_art(ui: &mut egui::Ui, rect: Rect) {
    egui::Panel::bottom("sidebar-art-space")
        .exact_size(rect.height() + EXPANDED_ART_GAP)
        .resizable(false)
        .show_separator_line(false)
        .frame(Frame::new())
        .show(ui, |_| {});
}

/// In grid mode content continues behind the shared fixed artwork.
fn paint_grid_art_mask(app: &App, ui: &egui::Ui, rect: Rect) {
    let bottom_fade_rect = Rect::from_min_max(
        pos2(ui.max_rect().left(), rect.bottom() - 64.0),
        pos2(ui.max_rect().right(), rect.bottom()),
    );
    super::widgets::paint_vertical_gradient(
        ui,
        bottom_fade_rect,
        egui::Color32::TRANSPARENT,
        app.palette.panel,
    );
    ui.painter().rect_filled(
        Rect::from_min_max(
            pos2(ui.max_rect().left(), rect.bottom()),
            ui.max_rect().right_bottom(),
        ),
        0.0,
        app.palette.panel,
    );
}

fn has_expanded_art(app: &App) -> bool {
    app.settings.art_expanded
        && app
            .now_playing_shown()
            .is_some_and(|now| now.art_url.is_some() || now.art_small.is_some())
}

fn expanded_art_side(ui: &egui::Ui) -> f32 {
    ui.max_rect()
        .width()
        .min(ui.max_rect().height() * 0.45)
        .max(80.0)
}

fn paint_expanded_art(app: &mut App, ui: &mut egui::Ui, rect: Rect) {
    let Some(now) = app.now_playing_shown() else {
        return;
    };
    let Some(url) = now.art_url.clone().or_else(|| now.art_small.clone()) else {
        return;
    };
    let album_id = now.album_id.clone();
    let show_id = now.show_id.clone();
    let palette = app.palette;
    ui.painter().add(
        egui::epaint::Shadow {
            offset: [0, 0],
            blur: 28,
            spread: 0,
            color: egui::Color32::from_black_alpha(if palette.dark { 120 } else { 40 }),
        }
        .as_shape(rect, egui::CornerRadius::same(8)),
    );
    super::widgets::playing_cover(
        ui,
        &palette,
        app.backend.art(),
        "sidebar-art",
        Some(&url),
        rect,
        8.0,
    );
    let art = ui.interact(rect, egui::Id::new("sidebar-art"), Sense::click());
    let chevron_rect = Rect::from_center_size(
        pos2(rect.right() - 16.0, rect.top() + 16.0),
        Vec2::splat(20.0),
    );
    let over_chevron = ui.rect_contains_pointer(chevron_rect);
    if art.hovered() || over_chevron {
        let chevron = ui.interact(
            chevron_rect,
            egui::Id::new("sidebar-art-collapse"),
            Sense::click(),
        );
        ui.painter().circle_filled(
            chevron_rect.center(),
            10.0,
            palette.panel.gamma_multiply(0.9),
        );
        Icon::ChevronDown.image(palette.text, 14.0).paint_at(
            ui,
            Rect::from_center_size(chevron_rect.center(), Vec2::splat(14.0)),
        );
        if chevron.clicked() {
            app.settings.art_expanded = false;
            app.actions.push(Action::SettingsChanged);
        }
    }
    if art.clicked() && !over_chevron {
        if let Some(id) = album_id {
            app.actions.push(Action::Open(Page::Album(id)));
        } else if let Some(id) = show_id {
            app.actions.push(Action::Open(Page::Show(id)));
        }
    }
}

/// Project the playlist shelf without changing its saved order or pins.
/// Ownership filtering is flat, like text search, so matching playlists in
/// collapsed folders remain reachable. Liked Songs belongs to the account.
#[cfg(all(test, feature = "demo"))]
fn playlist_rows(app: &App, sort: LibrarySort, needle: &str, entries: &mut Vec<Entry>) {
    playlist_rows_with(app, sort, needle, true, false, entries);
}

/// The playlist rows, in Spotify's folders where `tree` keeps them and the
/// order shows them, or flat. `whole` lists the whole Library, as the map
/// does: no folder opened or rolled up, and By You leaving nothing out.
fn playlist_rows_with(
    app: &App,
    sort: LibrarySort,
    needle: &str,
    tree: bool,
    whole: bool,
    entries: &mut Vec<Entry>,
) {
    let entered = if whole { None } else { entered_span(app) };
    let liked = liked_entry(app);
    if entered.is_none() && (needle.is_empty() || liked.name.to_lowercase().contains(needle)) {
        entries.push(liked);
    }
    // Local Files, once there is a folder or song to play from.
    if entered.is_none() && !app.local_sources().is_empty() {
        let local = local_files_entry(app);
        if needle.is_empty() || local.name.to_lowercase().contains(needle) {
            entries.push(local);
        }
    }
    let user_id = app.user_id().filter(|id| !id.is_empty());
    // Name keeps playlists inside their folders, as Spotify does, and sorts
    // each folder on its own (#651).
    let folders = tree
        && match sort {
            LibrarySort::Spotify => true,
            LibrarySort::Name => app
                .rootlist
                .iter()
                .any(|row| matches!(row, crate::player::RootlistEntry::FolderStart { .. })),
            _ => false,
        };
    if folders && needle.is_empty() {
        folder_rows_in(app, user_id.unwrap_or(""), whole, entries);
    } else if let Some(playlists) = app.library.playlists.get() {
        // Opened into a folder, a flat list holds only what the folder holds,
        // in folders inside it too.
        let inside: Option<std::collections::HashSet<&str>> = entered.map(|(start, end)| {
            app.shown_tree()[start..=end]
                .iter()
                .filter_map(|row| match row {
                    crate::player::RootlistEntry::Playlist(uri) => Some(uri.as_str()),
                    _ => None,
                })
                .collect()
        });
        for (index, playlist) in playlists.iter().enumerate() {
            if inside
                .as_ref()
                .is_some_and(|inside| !inside.contains(playlist.uri.as_str()))
            {
                continue;
            }
            if !whole
                && app.settings.library_by_you
                && !user_id.is_some_and(|id| playlist.owned_by(id))
            {
                continue;
            }
            if !needle.is_empty() && !playlist.shown_name().to_lowercase().contains(needle) {
                continue;
            }
            entries.push(playlist_entry(
                app.locale,
                playlist,
                index,
                user_id.unwrap_or(""),
                app.can_edit_playlist(playlist),
                0,
                EntryArt::of(app),
            ));
        }
    }
}

/// Playlist rows in account order, including collapsible folders (#95).
/// With By You on, the tree keeps its shape and its open and closed
/// folders but holds only the account's own playlists; a folder holding
/// none of them leaves the view.
#[cfg(all(test, feature = "demo"))]
fn folder_rows(app: &App, user_id: &str, entries: &mut Vec<Entry>) {
    folder_rows_in(app, user_id, false, entries);
}

/// [`folder_rows`], or with `whole` the whole tree: every folder open, none
/// entered, and By You leaving nothing out.
fn folder_rows_in(app: &App, user_id: &str, whole: bool, entries: &mut Vec<Entry>) {
    use crate::player::RootlistEntry;
    let Some(playlists) = app.library.playlists.get() else {
        return;
    };
    let by_uri: std::collections::HashMap<&str, (usize, &crate::api::models::Playlist)> = playlists
        .iter()
        .enumerate()
        .map(|(index, playlist)| (playlist.uri.as_str(), (index, playlist)))
        .collect();
    let by_you = app.settings.library_by_you && !whole;
    let keep = |uri: &str| {
        !by_you
            || by_uri
                .get(uri)
                .is_some_and(|(_, playlist)| playlist.owned_by(user_id))
    };
    let counts = folder_counts(&app.rootlist, keep);
    let totals = folder_counts(&app.rootlist, |_| true);
    let holdings = folder_holdings(&app.rootlist);
    let pins = shown_pins(app);
    // Opened into a folder, only what it holds is listed, from its own rows
    // down, whether or not it is rolled up in the tree.
    let entered = if whole { None } else { entered_span(app) };
    let rows = match entered {
        Some((start, end)) => &app.rootlist[start + 1..end],
        None => &app.rootlist[..],
    };
    let mut depth = 0u8;
    // Rows inside a rolled-up folder stay off the list; the stack knows
    // how deep the rolled-up one sits.
    let mut hidden_from: Option<u8> = None;
    let mut seen: std::collections::HashSet<&str> = std::collections::HashSet::new();
    for row in rows {
        match row {
            RootlistEntry::FolderStart { id, name } => {
                // The grid has no arrows: a folder there is a card that
                // opens, its contents inside it, as in Spotify's grid.
                let collapsed =
                    !whole && (app.settings.sidebar_grid || app.collapsed_folders.contains(id));
                let count = counts.get(id.as_str()).copied().unwrap_or(0);
                let (own_playlists, own_folders) =
                    holdings.get(id.as_str()).copied().unwrap_or_default();
                let total = totals.get(id.as_str()).copied().unwrap_or(0);
                if by_you && count == 0 && total > 0 && hidden_from.is_none() {
                    // Nothing of the account's inside: the folder and all it
                    // holds stay off the list. An empty folder stays in
                    // sight, as in the custom order.
                    hidden_from = Some(depth);
                } else if hidden_from.is_none() {
                    entries.push(folder_entry(
                        app,
                        user_id,
                        id,
                        name,
                        (collapsed, count),
                        (own_playlists, own_folders),
                        depth,
                    ));
                    if collapsed {
                        hidden_from = Some(depth);
                    }
                }
                depth += 1;
            }
            RootlistEntry::FolderEnd => {
                depth = depth.saturating_sub(1);
                if hidden_from == Some(depth) {
                    hidden_from = None;
                }
            }
            RootlistEntry::Playlist(uri) => {
                let Some((index, playlist)) = by_uri.get(uri.as_str()) else {
                    continue;
                };
                if !seen.insert(uri.as_str()) {
                    continue;
                }
                if !keep(uri) {
                    continue;
                }
                if hidden_from.is_some() && !pins.contains(uri) {
                    continue;
                }
                entries.push(playlist_entry(
                    app.locale,
                    playlist,
                    *index,
                    user_id,
                    app.can_edit_playlist(playlist),
                    depth,
                    EntryArt::of(app),
                ));
            }
        }
    }
    // Playlists the rootlist has not met yet, the newly followed, wait at
    // the end rather than vanish; they are in no folder.
    for (index, playlist) in playlists.iter().enumerate() {
        if entered.is_none() && !seen.contains(playlist.uri.as_str()) && keep(&playlist.uri) {
            entries.push(playlist_entry(
                app.locale,
                playlist,
                index,
                user_id,
                app.can_edit_playlist(playlist),
                0,
                EntryArt::of(app),
            ));
        }
    }
}

/// A folder's row: its name, what it holds itself (its own items and
/// folders, as Spotify counts them), rolled up or open.
fn folder_entry(
    app: &App,
    user_id: &str,
    id: &str,
    name: &str,
    (collapsed, count): (bool, usize),
    (own_playlists, own_folders): (usize, usize),
    depth: u8,
) -> Entry {
    Entry {
        image: None,
        grid_image: None,
        name: if name.is_empty() {
            gettext(app.locale, "Folder").into_owned()
        } else {
            name.to_owned()
        },
        subtitle: format!(
            "{} \u{2022} {}",
            gettext(app.locale, "Folder"),
            app.locale
                .folder_contents(own_playlists as u32, own_folders as u32)
        ),
        grid_subtitle: app
            .locale
            .folder_contents(own_playlists as u32, own_folders as u32),
        page: Page::Home,
        uri: String::new(),
        round: false,
        liked: false,
        owned: false,
        editable: false,
        playlist_index: None,
        folder: Some((id.to_owned(), collapsed, count)),
        depth,
        added_at: None,
        pin_key: (!user_id.is_empty()).then(|| crate::pins::folder_uri(user_id, id)),
    }
}

/// The rows of the folder the playlists are opened into, its markers
/// included; `None` at the top level, or once that folder is gone.
fn entered_span(app: &App) -> Option<(usize, usize)> {
    let id = app.library_folder.as_ref()?;
    crate::folders::folder_span(app.shown_tree(), id)
}

/// Where a drop below the last row goes: the end of the library, or, in an
/// opened folder, the end of that folder. A folder whose last row is
/// another folder takes the drop just before that one.
fn end_place(app: &App) -> Place {
    use crate::player::RootlistEntry;
    let Some((start, end)) = entered_span(app) else {
        return Place::End;
    };
    let tree = app.shown_tree();
    match &tree[end - 1] {
        RootlistEntry::Playlist(uri) => Place::AfterPlaylist(uri.clone()),
        RootlistEntry::FolderEnd => crate::folders::folders(&tree[start + 1..end])
            .into_iter()
            .rev()
            .find(|folder| {
                crate::folders::folder_span(tree, &folder.id)
                    .is_some_and(|(_, last)| last == end - 1)
            })
            .map_or_else(
                || inside_opened(app, start),
                |folder| Place::Before(Row::Folder(folder.id)),
            ),
        RootlistEntry::FolderStart { .. } => inside_opened(app, start),
    }
}

/// First inside the opened folder whose start marker is at `start`.
fn inside_opened(app: &App, start: usize) -> Place {
    match &app.shown_tree()[start] {
        RootlistEntry::FolderStart { id, .. } => Place::InFolder(id.clone()),
        _ => Place::End,
    }
}

/// The slot a drop line shows: where the row will land. Below an opened
/// folder that ends in a folder, Spotify's anchors place a playlist just
/// above that folder, so the line shows there.
fn landing_slot(app: &App, entries: &[Entry], slot: usize) -> usize {
    if slot != entries.len() || !shows_spotify_tree(app) {
        return slot;
    }
    // A pinned folder sits in the pin block, not where the tree has it;
    // the drop then stays at the end.
    let pinned = pinned_rows(entries, &shown_pins(app));
    match end_place(app) {
        Place::Before(Row::Folder(id)) => entries
            .iter()
            .skip(pinned)
            .position(|entry| {
                entry
                    .folder
                    .as_ref()
                    .is_some_and(|(held, _, _)| *held == id)
            })
            .map_or(slot, |at| pinned + at),
        _ => slot,
    }
}

/// The folder the Playlists shelf is opened into, while it still exists.
fn opened_folder(app: &App, filter: Filter) -> Option<String> {
    ((filter == Filter::Playlists || custom_order_shown(app)) && entered_span(app).is_some())
        .then(|| app.library_folder.clone())
        .flatten()
}

/// Where Back leads from an opened folder: the folder around it, or the
/// whole library.
fn way_back(app: &App, id: &str) -> Option<String> {
    crate::folders::parent(app.shown_tree(), &Row::Folder(id.to_string()))
}

/// Where the + button's new folder goes: inside the opened folder, else at
/// the top of the library.
fn new_folder_place(app: &App, filter: Filter) -> Place {
    match opened_folder(app, filter) {
        Some(id) => Place::InFolder(id),
        None => Place::Start,
    }
}

/// What each folder holds itself, its own playlists and its own folders,
/// as Spotify counts them.
fn folder_holdings(
    rootlist: &[crate::player::RootlistEntry],
) -> std::collections::HashMap<&str, (usize, usize)> {
    use crate::player::RootlistEntry;
    let mut open: Vec<&str> = Vec::new();
    let mut holdings = std::collections::HashMap::new();
    for row in rootlist {
        match row {
            RootlistEntry::FolderStart { id, .. } => {
                if let Some(parent) = open.last() {
                    holdings.entry(*parent).or_insert((0, 0)).1 += 1;
                }
                holdings.entry(id.as_str()).or_insert((0, 0));
                open.push(id);
            }
            RootlistEntry::FolderEnd => {
                open.pop();
            }
            RootlistEntry::Playlist(_) => {
                if let Some(parent) = open.last() {
                    holdings.entry(*parent).or_insert((0, 0)).0 += 1;
                }
            }
        }
    }
    holdings
}

/// How many playlists each folder holds, nested ones included, counting
/// only those `keep` lets through. One pass over the tree, so a library of
/// many folders does not walk it once for each.
fn folder_counts(
    rootlist: &[crate::player::RootlistEntry],
    keep: impl Fn(&str) -> bool,
) -> std::collections::HashMap<&str, usize> {
    use crate::player::RootlistEntry;
    let mut open: Vec<&str> = Vec::new();
    let mut counts = std::collections::HashMap::new();
    for row in rootlist {
        match row {
            RootlistEntry::FolderStart { id, .. } => {
                counts.entry(id.as_str()).or_insert(0);
                open.push(id);
            }
            RootlistEntry::FolderEnd => {
                open.pop();
            }
            RootlistEntry::Playlist(uri) if keep(uri) => {
                for id in &open {
                    *counts.entry(*id).or_insert(0) += 1;
                }
            }
            RootlistEntry::Playlist(_) => {}
        }
    }
    counts
}

/// The artwork widths a row and a grid card ask for on this display.
#[derive(Clone, Copy)]
struct EntryArt {
    row: u32,
    grid: u32,
}

impl EntryArt {
    fn of(app: &App) -> Self {
        Self {
            row: app.art_px(ROW_ART),
            grid: app.art_px(super::widgets::CARD_ART),
        }
    }
}

fn playlist_entry(
    locale: Locale,
    playlist: &crate::api::models::Playlist,
    index: usize,
    user_id: &str,
    editable: bool,
    depth: u8,
    art: EntryArt,
) -> Entry {
    Entry {
        image: playlist.shown_image(art.row),
        grid_image: playlist.shown_image(art.grid),
        name: playlist.shown_name().into_owned(),
        // Translators: {owner} is the name of the playlist's owner.
        subtitle: gettext(locale, "Playlist • {owner}")
            .replace("{owner}", &playlist.shown_owner_name()),
        grid_subtitle: playlist.shown_owner_name().into_owned(),
        page: Page::Playlist(playlist.id.clone()),
        uri: playlist.uri.clone(),
        round: false,
        liked: false,
        owned: playlist.owned_by(user_id),
        editable,
        playlist_index: Some(index),
        folder: None,
        depth,
        added_at: None,
        pin_key: None,
    }
}

/// The sidebar's width below which the Library's kinds, its order and By
/// You show their icons without their names.
const ICONS_ONLY_BELOW: f32 = 300.0;
/// The sidebar's inner margins, left and right together.
const SIDEBAR_MARGIN_X: f32 = 20.0;

/// The four ways the sidebar can show the Library.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum LibraryView {
    List,
    Grid,
    Circles,
    Tree,
    Graph,
}

impl LibraryView {
    const ALL: [Self; 5] = [
        Self::List,
        Self::Grid,
        Self::Circles,
        Self::Tree,
        Self::Graph,
    ];

    fn of(app: &App) -> Self {
        if app.sidebar_map_shown() {
            match app.map_layout(true) {
                crate::settings::MapLayout::Circles => Self::Circles,
                crate::settings::MapLayout::Tree => Self::Tree,
                crate::settings::MapLayout::Graph => Self::Graph,
            }
        } else if app.settings.sidebar_grid {
            Self::Grid
        } else {
            Self::List
        }
    }

    fn icon(self) -> Icon {
        match self {
            Self::List => Icon::LayoutList,
            Self::Grid => Icon::LayoutGrid,
            Self::Circles => Icon::MapCircles,
            Self::Tree => Icon::MapTree,
            Self::Graph => Icon::Network,
        }
    }

    fn label(self, locale: Locale) -> std::borrow::Cow<'static, str> {
        match self {
            Self::List => gettext(locale, "Show as list"),
            Self::Grid => gettext(locale, "Show as grid"),
            // Translators: Library sidebar view: the playlist map, each folder a circle around what it holds.
            Self::Circles => gettext(locale, "Show as circles"),
            // Translators: Library sidebar view: the playlist map as a round tree, each level of folders a ring further out.
            Self::Tree => gettext(locale, "Show as tree"),
            // Translators: Library sidebar view: the playlists placed by the songs they share, related ones joined and closer.
            Self::Graph => gettext(locale, "Show as relations"),
        }
    }

    fn choose(self, app: &mut App) {
        use crate::settings::MapLayout;
        let actions = match self {
            Self::List => [Action::SetLibraryGrid(false), Action::SetLibraryMap(false)],
            Self::Grid => [Action::SetLibraryGrid(true), Action::SetLibraryMap(false)],
            Self::Circles => [
                Action::SetMapLayout {
                    layout: MapLayout::Circles,
                    side: true,
                },
                Action::SetLibraryMap(true),
            ],
            Self::Tree => [
                Action::SetMapLayout {
                    layout: MapLayout::Tree,
                    side: true,
                },
                Action::SetLibraryMap(true),
            ],
            Self::Graph => [
                Action::SetMapLayout {
                    layout: MapLayout::Graph,
                    side: true,
                },
                Action::SetLibraryMap(true),
            ],
        };
        app.actions.extend(actions);
    }
}

/// The width of one view in [`view_toggle`].
const VIEW_CELL: f32 = 28.0;
/// The width [`view_toggle`] takes.
const VIEW_TOGGLE_WIDTH: f32 = VIEW_CELL * LibraryView::ALL.len() as f32 + 4.0;
/// The size of the icons in the Library's header.
const HEADER_ICON: f32 = 19.0;

/// The views side by side, the current one filled: one click to any.
/// In a menu, choosing one closes it, by key as well as by pointer.
fn view_toggle(app: &mut App, ui: &mut egui::Ui, in_menu: bool) {
    let palette = app.palette;
    let current = LibraryView::of(app);
    let (rect, _) = ui.allocate_exact_size(vec2(VIEW_TOGGLE_WIDTH, 34.0), Sense::hover());
    if ui.is_rect_visible(rect) {
        ui.painter()
            .rect_filled(rect, rect.height() / 2.0, palette.surface);
    }
    for (index, view) in LibraryView::ALL.into_iter().enumerate() {
        let cell = Rect::from_min_size(
            pos2(
                rect.left() + 2.0 + index as f32 * VIEW_CELL,
                rect.top() + 2.0,
            ),
            vec2(VIEW_CELL, rect.height() - 4.0),
        );
        // One map at a time: while Home, or pane 1's Library, shows its map,
        // this Library's waits.
        let blocked = matches!(
            view,
            LibraryView::Circles | LibraryView::Tree | LibraryView::Graph
        ) && !app.settings.home.both_maps
            && app.other_map_shown();
        let label = if blocked && app.home_map_shown() {
            // Translators: Hover text on the Library's map views while Home shows the playlist map, with one map at a time.
            gettext(app.locale, "Home shows the map now")
        } else if blocked {
            // Translators: Hover text on the map views of the Library in pane 2 while the Library in pane 1 shows the playlist map, with one map at a time.
            gettext(app.locale, "Pane 1 shows the map now")
        } else {
            view.label(app.locale)
        };
        let selected = view == current;
        let response = ui.interact(
            cell,
            ui.id().with(("library-view", index)),
            if blocked {
                Sense::hover()
            } else {
                Sense::click()
            },
        );
        response.widget_info(|| {
            egui::WidgetInfo::selected(
                egui::WidgetType::RadioButton,
                !blocked && ui.is_enabled(),
                selected,
                &*label,
            )
        });
        if ui.is_rect_visible(cell) {
            let hovered = response.hovered() || response.has_focus();
            if selected {
                ui.painter()
                    .rect_filled(cell, cell.height() / 2.0, palette.text);
            } else if hovered {
                ui.painter()
                    .rect_filled(cell, cell.height() / 2.0, palette.surface_hover);
            }
            let color = if selected {
                palette.window
            } else if blocked {
                palette.dim
            } else if hovered {
                palette.text
            } else {
                palette.secondary
            };
            theme::paint_icon(ui, view.icon(), cell, HEADER_ICON, color);
        }
        theme::focus_ring(ui, &response);
        if response.on_hover_text(label.as_ref()).clicked() {
            if !selected {
                view.choose(app);
            }
            if in_menu {
                ui.close();
            }
        }
    }
}

/// Draw Library navigation, shelf controls, search, and the visible rows.
/// Playlist ownership and text filters are applied before ordering and pin placement.
/// Whether the Library offers its own search. While a map is open beside
/// it, the map's search box above it is the Library's. A phone shows one
/// pane at a time, so Home's map behind the Library tab is not beside it,
/// and the Library keeps its own search.
fn library_keeps_its_search(app: &App) -> bool {
    let map_beside = app.sidebar_map_shown() || (app.home_map_shown() && !app.phone);
    !(app.settings.home.map_search && map_beside)
}

fn contents(app: &mut App, ui: &mut egui::Ui, grid_art: Option<Rect>) {
    let palette = app.palette;
    let locale = app.locale;
    ui.add_space(4.0);
    // Below this width the Library's filters show their icons alone.
    let icons = ui.max_rect().width() + SIDEBAR_MARGIN_X < ICONS_ONLY_BELOW;
    let mut shown = Shown::of(&app.settings.library_kinds);
    let filter = listed_shelves(app, shown)[0];
    // Both panes may show the Library, each with its own search line.
    let pane = app.drawing_middle_library();
    let show_search_id = egui::Id::new(("sidebar-show-search", pane));
    let mut show_search = ui
        .data(|data| data.get_temp::<bool>(show_search_id))
        .unwrap_or(false);
    let search_here = library_keeps_its_search(app);
    // A search typed above the map stays in sight here once it closes.
    if search_here && !app.library.filter.is_empty() {
        show_search = true;
    }

    let mut focus_search = false;

    // The views go on the header's line while it has room for them and the
    // heading too; otherwise on a line of their own just under it, so they
    // stay full size and one click away.
    let heading_room = {
        let heading = gettext(locale, "Library");
        ui.painter()
            .layout_no_wrap(heading.to_string(), theme::bold(15.0), palette.text)
            .size()
            .x
            + 6.0
            + 22.0
            + 8.0
    };
    let mut views_below = false;
    // The whole width a line of their own would have.
    let line_width = ui.available_width();
    // Over a computer's Library the pane's row stands above this header,
    // with back, Refresh, forward and the panes' buttons (round 181); a
    // phone's has none, so its header keeps its way back to the side.
    let row_above = !app.phone;
    ui.horizontal(|ui| {
        ui.add_space(6.0);
        theme::icon(ui, Icon::Library, 22.0, palette.secondary);
        ui.add_space(2.0);
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            if row_above {
                // The row has them.
            } else if app.library_in_middle() {
                // Translators: Button in the Library while it stands in the middle of the window: it goes back to the pane at the side.
                let back = gettext(locale, "Put the Library back at the side");
                if theme::icon_button(
                    ui,
                    Icon::ArrowLeftRight,
                    HEADER_ICON,
                    palette.secondary,
                    palette.text,
                    &back,
                )
                .clicked()
                {
                    app.actions.push(Action::SwapLibraryPage);
                }
            } else if !cfg!(target_os = "android")
                && theme::icon_button(
                    ui,
                    Icon::PanelLeft,
                    HEADER_ICON,
                    palette.secondary,
                    palette.text,
                    super::keys::platform_shortcut(
                        &gettext(locale, "Hide pane 2 (Ctrl+B)"),
                        &gettext(locale, "Hide pane 2 (Cmd+B)"),
                    ),
                )
                .clicked()
            {
                app.actions.push(Action::ToggleSidebar);
            }
            // How the Library is shown: rows, cards, or the map as circles or
            // as a tree, side by side so any is one click away. Where the
            // header has no room for all four, one button for the current
            // view opens them.
            // Undo and redo live in the top bar; where a narrow window drops
            // them from it, they show here once there is a Library change to
            // take back or make again.
            let undo_arrows =
                (app.can_undo() || app.can_redo()) && !super::topbar::undo_arrows_shown(ui.ctx());
            // Paint mode's brush (round 172); a phone has no room for its
            // bar.
            let brush = !app.phone;
            let buttons = if undo_arrows { 4.0 } else { 2.0 } + if brush { 1.0 } else { 0.0 };
            let others = buttons * (HEADER_ICON + theme::ICON_BUTTON_PAD)
                + (buttons + 1.0) * ui.spacing().item_spacing.x;
            if ui.available_width() >= VIEW_TOGGLE_WIDTH + others + heading_room {
                view_toggle(app, ui, false);
            } else if line_width >= VIEW_TOGGLE_WIDTH + 12.0 {
                views_below = true;
            } else {
                // Translators: Library sidebar button: choose to show the Library as rows, cover cards or the playlist map.
                let view = gettext(locale, "Show as");
                let response = theme::icon_button(
                    ui,
                    LibraryView::of(app).icon(),
                    HEADER_ICON,
                    palette.secondary,
                    palette.text,
                    &view,
                );
                egui::Popup::menu(&response)
                    .frame(super::widgets::menu_frame(&palette))
                    .show(|ui| view_toggle(app, ui, true));
            }
            // One item never deserved a menu: the plus creates directly.
            // Where folders can be made there are two, as in Spotify's apps.
            if tree_editable(app) {
                let response = theme::icon_button(
                    ui,
                    Icon::Plus,
                    HEADER_ICON,
                    palette.secondary,
                    palette.text,
                    &gettext(locale, "Create a playlist or folder"),
                );
                egui::Popup::menu(&response)
                    .frame(super::widgets::menu_frame(&palette))
                    .show(|ui| {
                        ui.set_min_width(200.0);
                        ui.set_max_width(300.0);
                        if super::widgets::menu_item(
                            ui,
                            &palette,
                            Some(Icon::ListMusic),
                            &gettext(locale, "Playlist"),
                        ) {
                            app.actions.push(Action::ShowDialog(Dialog::CreatePlaylist {
                                name: String::new(),
                                public: false,
                                add_uris: Vec::new(),
                                into: None,
                            }));
                        }
                        if super::widgets::menu_item(
                            ui,
                            &palette,
                            Some(Icon::Library),
                            &gettext(locale, "Folder"),
                        ) {
                            app.actions.push(Action::ShowDialog(new_folder(
                                new_folder_place(app, filter),
                                None,
                                custom_order_shown(app),
                            )));
                        }
                    });
            } else if theme::icon_button(
                ui,
                Icon::Plus,
                HEADER_ICON,
                palette.secondary,
                palette.text,
                &gettext(locale, "Create a playlist"),
            )
            .clicked()
            {
                app.actions.push(Action::ShowDialog(Dialog::CreatePlaylist {
                    name: String::new(),
                    public: false,
                    add_uris: Vec::new(),
                    into: None,
                }));
            }
            if search_here
                && theme::icon_button(
                    ui,
                    Icon::Search,
                    HEADER_ICON,
                    palette.secondary,
                    palette.text,
                    &gettext(locale, "Search Your Library"),
                )
                .clicked()
            {
                show_search = !show_search;
                if show_search {
                    focus_search = true;
                } else {
                    app.library.filter.clear();
                }
            }
            if brush {
                super::item_colour::brush_button(app, ui, HEADER_ICON);
            }
            // Laid out right to left: Redo first, so Undo stands on its left.
            if undo_arrows {
                let redo = super::keys::platform_shortcut(
                    &gettext(locale, "Redo (Ctrl+Y)"),
                    &gettext(locale, "Redo (Cmd+Shift+Z)"),
                )
                .to_owned();
                let undo = super::keys::platform_shortcut(
                    &gettext(locale, "Undo (Ctrl+Z)"),
                    &gettext(locale, "Undo (Cmd+Z)"),
                )
                .to_owned();
                for (icon, enabled, text, action) in [
                    (Icon::Redo, app.can_redo(), redo, Action::Redo),
                    (Icon::Undo, app.can_undo(), undo, Action::Undo),
                ] {
                    let color = if enabled {
                        palette.secondary
                    } else {
                        palette.dim
                    };
                    let response = ui.add_enabled_ui(enabled, |ui| {
                        theme::icon_button(ui, icon, HEADER_ICON, color, palette.text, &text)
                    });
                    if response.inner.clicked() {
                        app.actions.push(action);
                    }
                }
            }
            // The buttons come first; the heading takes the space left,
            // a little smaller where a translation runs long, and gives way
            // to them in the narrowest sidebar, where the icon still names
            // the section.
            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                let heading = gettext(locale, "Library");
                let room = ui.available_width() - 6.0;
                let fits = [15.0, 14.0, 13.0, 12.0].into_iter().find(|&size| {
                    ui.painter()
                        .layout_no_wrap(heading.to_string(), theme::bold(size), palette.text)
                        .size()
                        .x
                        <= room
                });
                if let Some(size) = fits {
                    theme::text(ui, heading, theme::bold(size), palette.text);
                }
            });
        });
    });
    if views_below {
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            ui.add_space(6.0);
            view_toggle(app, ui, false);
        });
    }
    ui.add_space(6.0);

    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
        let kinds = [
            (Filter::Playlists, gettext(locale, "Playlists")),
            (Filter::Albums, gettext(locale, "Albums")),
            (Filter::Artists, gettext(locale, "Artists")),
            (Filter::Podcasts, gettext(locale, "Podcasts")),
        ];
        // Each kind shows its icon and name, or its icon alone in a
        // narrow sidebar.
        // Each kind is a checkbox: tick several to list them together,
        // or none to list them all.
        for (value, label) in kinds {
            let ticked = shown.has(value);
            let response = if icons {
                theme::soft_icon_button(ui, &palette, kind_icon(value), &label, ticked)
            } else {
                theme::soft_button(ui, &palette, Some(kind_icon(value)), &label, ticked)
            };
            response.widget_info(|| {
                egui::WidgetInfo::selected(
                    egui::WidgetType::Checkbox,
                    ui.is_enabled(),
                    ticked,
                    &*label,
                )
            });
            if response.clicked() {
                shown = shown.toggled(value);
                app.actions.push(Action::SetLibraryKinds(shown.ticked()));
            }
        }
    });
    let shelves = listed_shelves(app, shown);
    let mixed = shelves.len() > 1;
    let filter = shelves[0];
    let sort = if mixed {
        mixed_sort(app, &shelves)
    } else {
        selected_sort(app, filter)
    };
    ui.add_space(4.0);
    ui.horizontal_wrapped(|ui| {
        // Translators: Library filter for playlists created by the signed-in user.
        let by_you_label = gettext(locale, "By You");
        let by_you_shown = shelves.contains(&Filter::Playlists);
        if mixed {
            mixed_sort_menu(app, ui, &shelves, sort, icons);
        } else {
            sort_menu(app, ui, filter, sort, icons);
        }
        if by_you_shown {
            let label = by_you_label;
            let by_you = app.settings.library_by_you;
            let response = if icons {
                theme::soft_icon_button(ui, &palette, Icon::User, &label, by_you)
            } else {
                theme::soft_button(ui, &palette, Some(Icon::User), &label, by_you)
            };
            response.widget_info(|| {
                egui::WidgetInfo::selected(
                    egui::WidgetType::Button,
                    ui.is_enabled(),
                    by_you,
                    &*label,
                )
            });
            if response.clicked() {
                app.actions.push(Action::SetLibraryByYou(!by_you));
            }
        }
    });
    ui.data_mut(|data| data.insert_temp(show_search_id, show_search));
    if show_search && search_here {
        ui.add_space(4.0);
        let response = super::widgets::search_field(
            ui,
            &palette,
            app.locale,
            egui::Id::new(("sidebar-search", pane)),
            &mut app.library.filter,
            &gettext(locale, "Search in Your Library"),
            ui.available_width() - 4.0,
        );
        if focus_search {
            response.request_focus();
        }
    }
    ui.add_space(6.0);
    // Paint mode's bar along the foot; the rows and the map go in the room
    // above it, and never over the controls above or the bar.
    let rest = super::item_colour::paint_bar(app, ui);
    let mut body = ui.new_child(
        egui::UiBuilder::new()
            .id_salt("library-body")
            .max_rect(rest)
            .layout(*ui.layout()),
    );
    body.set_clip_rect(rest.intersect(ui.clip_rect()));
    if cfg!(any(test, feature = "demo")) {
        ui.data_mut(|data| {
            data.insert_temp(egui::Id::new(("library-body-rect", pane)), rest)
        });
    }
    let ui = &mut body;

    // Make sure every listed kind is loading.
    for &shelf in &shelves {
        keep_shelf_loading(app, shelf, sort);
    }
    // The map in place of the rows: an open folder is its root, and the
    // way back out is on the map too.
    if app.sidebar_map_shown() {
        super::playlist_map::sidebar(app, ui);
        return;
    }

    // Opened into a folder: its name, and the way back to the folder that
    // holds it, or to the whole library.
    if (filter == Filter::Playlists || custom_order_shown(app))
        && let Some((start, _)) = entered_span(app)
        && let crate::player::RootlistEntry::FolderStart { id, name } = &app.shown_tree()[start]
    {
        let back = way_back(app, id);
        let name = if name.is_empty() {
            gettext(locale, "Folder").into_owned()
        } else {
            name.clone()
        };
        ui.horizontal(|ui| {
            ui.add_space(2.0);
            let response = theme::icon_button(
                ui,
                Icon::ArrowLeft,
                16.0,
                palette.secondary,
                palette.text,
                &gettext(locale, "Back"),
            );
            if response.clicked() {
                ui.data_mut(|data| data.insert_temp(last_click_id(), response.id));
                app.actions.push(Action::EnterLibraryFolder(back));
            }
            theme::icon(ui, Icon::Library, 18.0, palette.secondary);
            theme::text(ui, name, theme::bold(14.0), palette.text);
        });
        ui.add_space(4.0);
    }
    let needle = app.library.filter.trim().to_lowercase();
    let LibraryRows {
        entries,
        group_starts,
        loading,
        error,
        more_pages,
    } = library_rows(app, &shelves, &needle);
    let custom_order = custom_order_shown(app);
    let pins = shown_pins(app);
    let pinned_rows = pinned_rows(&entries, &pins);
    let playing_context = app.playing_context_uri();
    let context_playing = app.believed_playing();
    let current_page = app.page().clone();

    // Each opened folder starts at its top, and the library keeps its own
    // place for the way back.
    let opened = opened_folder(app, filter);
    crate::autoscroll::show(
        ui,
        egui::ScrollArea::vertical()
            .id_salt(("sidebar-list", opened))
            .auto_shrink([false, false]),
        egui::Vec2b::new(false, true),
        |ui| {
            if egui::DragAndDrop::has_payload_of_type::<DragTrack>(ui.ctx())
                || egui::DragAndDrop::has_payload_of_type::<DragEntry>(ui.ctx())
            {
                super::widgets::scroll_during_drag(ui);
            }
            if loading {
                super::widgets::loading_row(ui, &palette, app.locale);
            }
            if let Some(error) = &error {
                super::widgets::error_row(ui, app, error, None);
            }
            if entries.is_empty() && !loading && error.is_none() {
                ui.add_space(12.0);
                theme::subtle(
                    ui,
                    &palette,
                    &if needle.is_empty() {
                        gettext(app.locale, "Nothing here yet.")
                    } else {
                        gettext(app.locale, "No matches.")
                    },
                );
            }
            if app.settings.sidebar_grid {
                library_grid(
                    app,
                    ui,
                    &entries,
                    &group_starts,
                    (!mixed).then_some(filter),
                    custom_order,
                    pinned_rows,
                    grid_art,
                );
                for page in &more_pages {
                    super::widgets::load_more_when_near_end(ui, app, page.clone(), true);
                }
                ui.add_space(grid_art.map_or(0.0, |rect| ui.max_rect().bottom() - rect.top()));
                return;
            }

            let compact = app.settings.sidebar_compact;
            let row_height = if compact {
                COMPACT_ROW_HEIGHT
            } else {
                DEFAULT_ROW_HEIGHT
            };
            let colours = folder_colours(app, ui, &entries);
            let pictures = app.folder_pictures.uris();
            let painting = app.painting().is_some();
            // Calculate drop positions from fixed row height because rows shift
            // before drawing.
            let list_top = ui.cursor().top();
            let pointer = ui.ctx().pointer_latest_pos().filter(|pos| {
                ui.clip_rect().contains(*pos) && ui.rect_contains_pointer(ui.clip_rect())
            });
            // Tracks may drop on Liked Songs or playlists that take songs
            // from this account.
            let dragging_song = egui::DragAndDrop::has_payload_of_type::<DragTrack>(ui.ctx());
            let drop_target = dragging_song
                .then_some(pointer)
                .flatten()
                .map(|pos| ((pos.y - list_top) / row_height).floor())
                .filter(|row| *row >= 0.0 && *row < entries.len() as f32)
                .map(|row| row as usize)
                .filter(|row| entries[*row].liked || entries[*row].editable);
            // Sidebar entries, including Liked Songs, drop between rows.
            // Rows of several kinds keep their shared order: none moves; nor
            // do they while this pane paints, whatever another pane drags.
            let reordering = (!mixed || custom_order)
                && !painting
                && egui::DragAndDrop::has_payload_of_type::<DragEntry>(ui.ctx());
            // Over the middle of a folder's row, the row goes inside it.
            let into_folder = reordering
                .then_some(pointer)
                .flatten()
                .and_then(|pos| {
                    let at = (pos.y - list_top) / row_height;
                    let index = at.floor();
                    (index >= 0.0 && (0.25..0.75).contains(&(at - index))).then_some(index as usize)
                })
                .and_then(|index| folder_drop(app, ui.ctx(), &entries, index));
            let reorder_slot = into_folder
                .is_none()
                .then_some(reordering)
                .filter(|on| *on)
                .and(pointer)
                .map(|pos| {
                    let slot = (((pos.y - list_top) / row_height).round().max(0.0) as usize)
                        .min(entries.len());
                    landing_slot(app, &entries, slot)
                });
            let art = app.backend.art().clone();
            super::widgets::virtual_rows(ui, entries.len(), row_height, |ui, index| {
                let entry = &entries[index];
                if !app.settings.sidebar_compact
                    && let Some(image) = &entry.image
                {
                    // Prepare the enlarged preview before this row is opened.
                    app.softened_covers.texture(ui.ctx(), &art, image);
                }
                let droppable = entry.liked || entry.editable;
                let drop_hover = drop_target == Some(index)
                    || into_folder.as_ref().is_some_and(|(at, _)| *at == index);
                let active = entry.folder.is_none() && entry.page == current_page;
                // Liked Songs has no URI of its own here; Spotify plays it
                // as the account's collection context.
                let current = entry_is_playing_context(entry, playing_context.as_deref());
                let playing = context_playing && current;
                let pinned = pins.iter().any(|key| key == entry.ordering_key());
                // A playlist with a change Spotify refused.
                let sync = entry
                    .uri
                    .strip_prefix("spotify:playlist:")
                    .and_then(|id| app.playlist_sync(id))
                    .filter(|sync| matches!(sync, crate::model::RowSync::Failed(_)));
                let (_, rect) = ui.allocate_space(vec2(ui.available_width(), row_height));
                if group_starts.contains(&index) {
                    group_line(ui, &palette, rect.x_range(), rect.top());
                }
                let id = ui.id().with((
                    "library-row",
                    &entry.uri,
                    entry.liked,
                    entry.folder.as_ref().map(|(id, _, _)| id),
                ));
                let response = ui.interact(rect, id, super::widgets::row_sense());
                response.widget_info(|| {
                    egui::WidgetInfo::selected(
                        egui::WidgetType::Button,
                        ui.is_enabled(),
                        active,
                        if let Some((_, collapsed, _)) = &entry.folder {
                            app.locale.folder_state_label(&entry.name, *collapsed)
                        } else {
                            entry.name.clone()
                        },
                    )
                });
                // Animate rows around the current track or entry drop target.
                let shift = ui.ctx().animate_value_with_time(
                    ui.id().with(("drop-shift", index)),
                    if let Some(slot) = reorder_slot {
                        if index < slot { -4.0 } else { 4.0 }
                    } else {
                        match drop_target {
                            Some(target) if index < target => -4.0,
                            Some(target) if index > target => 4.0,
                            _ => 0.0,
                        }
                    },
                    crate::motion::seconds(ui.ctx(), 0.12),
                );
                let rect = rect.translate(vec2(0.0, shift));
                // Set when the cover play button takes a click, so a double
                // click on it does not also play from the row.
                let mut cover_took_click = false;
                if ui.is_rect_visible(rect) {
                    if active {
                        ui.painter()
                            .rect_filled(rect, CornerRadius::same(6), palette.surface);
                    } else if response.hovered() {
                        ui.painter().rect_filled(
                            rect,
                            CornerRadius::same(6),
                            palette.surface_hover.gamma_multiply(0.6),
                        );
                    }
                    if drop_hover {
                        ui.painter().rect_filled(
                            rect,
                            CornerRadius::same(6),
                            palette.accent.gamma_multiply(0.18),
                        );
                        ui.painter().rect_stroke(
                            rect,
                            CornerRadius::same(6),
                            egui::Stroke::new(1.5, palette.accent),
                            egui::StrokeKind::Inside,
                        );
                    }
                    let name_color = if playing {
                        palette.accent
                    } else {
                        palette.text
                    };
                    let indent = f32::from(entry.depth) * 14.0;
                    if let Some((folder_id, collapsed, _)) = &entry.folder {
                        let chevron = if *collapsed {
                            Icon::ChevronRight
                        } else {
                            Icon::ChevronDown
                        };
                        let left = rect.left() + LIBRARY_ITEM_PADDING + indent;
                        let chevron_rect = Rect::from_center_size(
                            pos2(left + 8.0, rect.center().y),
                            Vec2::splat(16.0),
                        );
                        // The chevron rolls the folder up or out in place; the
                        // rest of the row opens it.
                        // In paint mode the whole row paints.
                        let toggle = ui.interact(
                            chevron_rect.expand(6.0),
                            id.with("chevron"),
                            if painting {
                                Sense::hover()
                            } else {
                                Sense::click()
                            },
                        );
                        let locale = app.locale;
                        toggle.widget_info(|| {
                            egui::WidgetInfo::labeled(
                                egui::WidgetType::Button,
                                ui.is_enabled(),
                                locale.folder_toggle_label(&entry.name, *collapsed),
                            )
                        });
                        theme::focus_ring(ui, &toggle);
                        if toggle.clicked() {
                            app.actions
                                .push(Action::ToggleLibraryFolder(folder_id.clone()));
                            cover_took_click = true;
                        }
                        chevron
                            .image(
                                if toggle.hovered() {
                                    palette.text
                                } else {
                                    palette.secondary
                                },
                                16.0,
                            )
                            .paint_at(ui, chevron_rect);
                        let colour = colours.get(folder_id).copied();
                        // In the map's colours: a bar at the row's edge, and
                        // the folder's icon.
                        if let Some(colour) = colour {
                            ui.painter().rect_filled(
                                Rect::from_center_size(
                                    pos2(rect.left() + 2.0, rect.center().y),
                                    vec2(3.0, rect.height() * 0.6),
                                ),
                                CornerRadius::same(2),
                                colour,
                            );
                        }
                        // The folder's picture in the icon's place, if it
                        // has one (round 182).
                        let slot = Rect::from_center_size(
                            pos2(left + 30.0, rect.center().y),
                            Vec2::splat(20.0),
                        );
                        let picture = pictures.get(folder_id).is_some_and(|uri| {
                            super::widgets::paint_picture(ui.painter(), uri, slot, 4.0, 1.0)
                        });
                        if !picture {
                            Icon::Library
                                .image(colour.unwrap_or(palette.secondary), 20.0)
                                .paint_at(ui, slot);
                        }
                        let text_left = left + 46.0;
                        let text_right = rect.right() - LIBRARY_ITEM_PADDING;
                        let painter = ui.painter().with_clip_rect(Rect::from_min_max(
                            pos2(text_left, rect.top()),
                            pos2(text_right, rect.bottom()),
                        ));
                        crate::bidi::paint_line(
                            &painter,
                            text_left,
                            text_right,
                            rect.center().y - if compact { 0.0 } else { 9.0 },
                            &entry.name,
                            theme::medium(if compact { 13.5 } else { 14.0 }),
                            name_color,
                        );
                        if !compact {
                            crate::bidi::paint_line(
                                &painter,
                                text_left,
                                text_right,
                                rect.center().y + 10.0,
                                &entry.subtitle,
                                theme::regular(12.5),
                                palette.secondary,
                            );
                        }
                    } else if compact {
                        let text_left = rect.left() + LIBRARY_ITEM_PADDING + indent;
                        let text_right = rect.right()
                            - if playing || pinned || sync.is_some() {
                                28.0
                            } else {
                                LIBRARY_ITEM_PADDING
                            };
                        let painter = ui.painter().with_clip_rect(Rect::from_min_max(
                            pos2(text_left, rect.top()),
                            pos2(text_right, rect.bottom()),
                        ));
                        crate::bidi::paint_line(
                            &painter,
                            text_left,
                            text_right,
                            rect.center().y,
                            &entry.name,
                            theme::medium(13.5),
                            name_color,
                        );
                    } else {
                        let cover_rect = Rect::from_center_size(
                            pos2(
                                rect.left() + LIBRARY_ITEM_PADDING + indent + 22.0,
                                rect.center().y,
                            ),
                            Vec2::splat(ROW_ART),
                        );
                        if entry.liked {
                            liked_cover(ui, cover_rect, 6.0);
                        } else if entry.page == Page::LocalFiles {
                            local_files_cover(ui, &palette, cover_rect, 6.0);
                        } else {
                            super::widgets::paint_cover(
                                ui,
                                &palette,
                                entry.image.as_deref(),
                                cover_rect,
                                if entry.round { 22.0 } else { 6.0 },
                                if entry.round { Icon::User } else { Icon::Music },
                                Some(app.backend.art()),
                            );
                        }
                        let text_left = cover_rect.right() + 12.0;
                        let text_right = rect.right()
                            - if playing || pinned || sync.is_some() {
                                28.0
                            } else {
                                LIBRARY_ITEM_PADDING
                            };
                        let painter = ui.painter().with_clip_rect(Rect::from_min_max(
                            pos2(text_left, rect.top()),
                            pos2(text_right, rect.bottom()),
                        ));
                        crate::bidi::paint_line(
                            &painter,
                            text_left,
                            text_right,
                            rect.center().y - 9.0,
                            &entry.name,
                            theme::medium(14.0),
                            name_color,
                        );
                        crate::bidi::paint_line(
                            &painter,
                            text_left,
                            text_right,
                            rect.center().y + 10.0,
                            &entry.subtitle,
                            theme::regular(12.5),
                            palette.secondary,
                        );
                        // Hovering the art offers to play right from here,
                        // except in paint mode.
                        if !painting {
                            cover_took_click = cover_play_button(
                                app, ui, entry, index, cover_rect, &response, current,
                            );
                        }
                    }
                    // A playlist with a colour of its own: the bar a folder
                    // has, in its colour.
                    if entry.folder.is_none()
                        && let Some(colour) = colours.get(entry.uri()).copied()
                    {
                        ui.painter().rect_filled(
                            Rect::from_center_size(
                                pos2(rect.left() + 2.0, rect.center().y),
                                vec2(3.0, rect.height() * 0.6),
                            ),
                            CornerRadius::same(2),
                            colour,
                        );
                    }
                    if playing {
                        let icon_rect = Rect::from_center_size(
                            pos2(rect.right() - 16.0, rect.center().y),
                            Vec2::splat(16.0),
                        );
                        Icon::Volume2
                            .image(palette.accent, 16.0)
                            .paint_at(ui, icon_rect);
                    } else if let Some(crate::model::RowSync::Failed(_)) = &sync {
                        // A change on its way has no mark here: its rows
                        // are dimmed on the playlist's page instead.
                        let icon_rect = Rect::from_center_size(
                            pos2(rect.right() - 16.0, rect.center().y),
                            Vec2::splat(13.0),
                        );
                        Icon::CircleAlert
                            .image(palette.danger, 13.0)
                            .paint_at(ui, icon_rect);
                    } else if pinned {
                        let icon_rect = Rect::from_center_size(
                            pos2(rect.right() - 16.0, rect.center().y),
                            Vec2::splat(13.0),
                        );
                        Icon::Pin
                            .image(palette.secondary, 13.0)
                            .paint_at(ui, icon_rect);
                    }
                    // Rows that cannot take the song step back a little.
                    if dragging_song && !droppable {
                        ui.painter().rect_filled(
                            rect,
                            CornerRadius::same(6),
                            palette.panel.gamma_multiply(0.5),
                        );
                    }
                }
                finish_entry_interaction(
                    app,
                    ui,
                    &response,
                    entry,
                    cover_took_click,
                    custom_order,
                    true,
                );
            });
            if let Some((_, action)) = into_folder
                && ui.input(|input| input.pointer.button_released(egui::PointerButton::Primary))
                && egui::DragAndDrop::take_payload::<DragEntry>(ui.ctx()).is_some()
            {
                app.actions.push(action);
            }
            if let Some(slot) = reorder_slot {
                // A line in the gap the rows opened, so the eye lands
                // where the row will.
                let y = list_top + slot as f32 * row_height;
                ui.painter().hline(
                    ui.max_rect().x_range().shrink(6.0),
                    y,
                    egui::Stroke::new(2.0, palette.accent),
                );
                if ui.input(|input| input.pointer.button_released(egui::PointerButton::Primary))
                    && let Some(drag) = egui::DragAndDrop::take_payload::<DragEntry>(ui.ctx())
                {
                    if custom_order {
                        drop_custom_row(app, &entries, slot, &drag.uri);
                    } else if filter == Filter::Playlists {
                        drop_playlist_row(app, &entries, pinned_rows, slot, &drag.uri);
                    } else {
                        drop_row(app, &entries, pinned_rows, slot, &drag.uri);
                    }
                }
            }
            for page in &more_pages {
                super::widgets::load_more_when_near_end(ui, app, page.clone(), true);
            }
        },
    );
}

const EXPANDED_ART_GAP: f32 = 10.0;
const LIBRARY_ITEM_PADDING: f32 = 8.0;
/// The cover of a list row.
const ROW_ART: f32 = 44.0;
const GRID_MIN_CARD_WIDTH: f32 = 108.0;
const GRID_MAX_COLUMNS: usize = 4;
const GRID_TEXT_HEIGHT: f32 = 44.0;

#[derive(Clone, Copy)]
struct GridLayout {
    columns: usize,
    card_width: f32,
    card_height: f32,
    row_height: f32,
}

fn grid_layout(width: f32) -> GridLayout {
    let columns = ((width / GRID_MIN_CARD_WIDTH).floor() as usize).clamp(2, GRID_MAX_COLUMNS);
    let card_width = (width / columns as f32).max(1.0);
    let card_height = card_width + GRID_TEXT_HEIGHT;
    GridLayout {
        columns,
        card_width,
        card_height,
        row_height: card_height,
    }
}

fn paint_grid_text(
    ui: &egui::Ui,
    rect: Rect,
    text: &str,
    font: egui::FontId,
    color: egui::Color32,
) {
    let galley = crate::bidi::layout(
        ui.painter(),
        text,
        font,
        color,
        rect.width(),
        1,
        Some(crate::bidi::ELLIPSIS),
    );
    ui.painter()
        .galley(crate::bidi::galley_pos(rect, &galley), galley, color);
}

/// The card whose middle is under `pointer`, away from the gaps either
/// side where a card drops beside it.
fn grid_card_middle(pointer: egui::Pos2, origin: egui::Pos2, layout: GridLayout) -> Option<usize> {
    let x = pointer.x - origin.x;
    let y = pointer.y - origin.y;
    if x < 0.0 || y < 0.0 {
        return None;
    }
    let column = (x / layout.card_width).floor() as usize;
    let across = x / layout.card_width - column as f32;
    (column < layout.columns && (0.25..0.75).contains(&across))
        .then(|| (y / layout.row_height).floor() as usize * layout.columns + column)
}

/// The row being dragged, dropped on the folder at `index`, goes inside it,
/// at its top: the move, in the tree the Library shows, if that tree takes
/// it. Spotify's tree holds only playlists and folders, and only once it can
/// be changed; Sirensong custom order holds anything.
fn folder_drop(
    app: &App,
    ctx: &egui::Context,
    entries: &[Entry],
    index: usize,
) -> Option<(usize, Action)> {
    let (id, _, _) = entries.get(index)?.folder.as_ref()?;
    let drag = egui::DragAndDrop::payload::<DragEntry>(ctx)?;
    let custom = custom_order_shown(app);
    if !custom && !app.folders_editable() {
        return None;
    }
    let place = Place::InFolder(id.clone());
    let edit = match crate::folders::start_id(&drag.uri) {
        Some(folder) => FolderEdit::MoveFolder {
            id: folder.to_string(),
            place,
        },
        None => FolderEdit::MovePlaylist {
            uri: drag.uri.clone(),
            place,
        },
    };
    let tree = if custom {
        app.shown_tree()
    } else {
        &app.rootlist
    };
    crate::folders::apply(tree, &edit).ok()?;
    Some((
        index,
        if custom {
            Action::EditLibraryTree(edit)
        } else {
            Action::EditFolders(edit)
        },
    ))
}

fn grid_reorder_slot(
    pointer: egui::Pos2,
    origin: egui::Pos2,
    layout: GridLayout,
    count: usize,
) -> usize {
    let row = ((pointer.y - origin.y) / layout.row_height)
        .floor()
        .max(0.0) as usize;
    let column = ((pointer.x - origin.x) / layout.card_width)
        .floor()
        .max(0.0)
        .min((layout.columns - 1) as f32) as usize;
    let after = pointer.x - origin.x - column as f32 * layout.card_width > layout.card_width / 2.0;
    (row * layout.columns + column + usize::from(after)).min(count)
}

/// The grid's rows as ranges of `entries`, `columns` to a row, each group
/// from a fresh row.
fn grid_rows(count: usize, columns: usize, group_starts: &[usize]) -> Vec<(usize, usize)> {
    let mut rows = Vec::new();
    let mut bounds: Vec<usize> = group_starts
        .iter()
        .copied()
        .filter(|start| *start > 0 && *start < count)
        .collect();
    bounds.push(count);
    let mut start = 0;
    for end in bounds {
        let mut at = start;
        while at < end {
            rows.push((at, (at + columns.max(1)).min(end)));
            at += columns.max(1);
        }
        start = end;
    }
    rows
}

/// `filter` is the one kind listed, whose cards can be moved; `None` for
/// several kinds, whose shared order keeps them where they are.
#[allow(clippy::too_many_arguments)]
/// The colours of the folders among `entries`, as the map colours them,
/// and of the playlists with a colour of their own, by URI, while the
/// Library marks them so: worked out again twice a second at most, as the
/// Library, its open folder and the colours chosen change.
fn folder_colours(
    app: &App,
    ui: &egui::Ui,
    entries: &[Entry],
) -> std::sync::Arc<std::collections::HashMap<String, egui::Color32>> {
    // In paint mode they show whatever the setting, so a press shows.
    if !(app.settings.home.sidebar_folder_colours || app.painting().is_some())
        || entries.iter().all(|entry| {
            entry.folder.is_none() && !app.settings.item_colours.contains_key(entry.uri())
        })
    {
        return std::sync::Arc::default();
    }
    let id = egui::Id::new("sidebar-folder-colours");
    let key = {
        use std::hash::{Hash, Hasher};
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        app.library_folder.hash(&mut hasher);
        app.settings.home.map_absolute_colours.hash(&mut hasher);
        app.palette.dark.hash(&mut hasher);
        app.settings.item_colours.hash(&mut hasher);
        entries.len().hash(&mut hasher);
        hasher.finish()
    };
    let now = ui.input(|input| input.time);
    if let Some((when, held, colours)) =
        ui.data(|data| data.get_temp::<(f64, u64, std::sync::Arc<std::collections::HashMap<String, egui::Color32>>)>(id))
        && held == key
        && now - when < 0.5
    {
        return colours;
    }
    let colours = std::sync::Arc::new(super::playlist_map::folder_colours(app));
    ui.data_mut(|data| data.insert_temp(id, (now, key, colours.clone())));
    colours
}

#[allow(clippy::too_many_arguments)]
fn library_grid(
    app: &mut App,
    ui: &mut egui::Ui,
    entries: &[Entry],
    group_starts: &[usize],
    filter: Option<Filter>,
    custom_order: bool,
    pinned_rows: usize,
    grid_art: Option<Rect>,
) {
    // An opened empty folder has no cards, but a card let go over it still
    // goes inside it, so the grid carries on with none.
    let colours = folder_colours(app, ui, entries);
    let pictures = app.folder_pictures.uris();
    let palette = app.palette;
    let pins = shown_pins(app);
    let playing_context = app.playing_context_uri();
    let context_playing = app.believed_playing();
    let current_page = app.page().clone();
    let layout = grid_layout(ui.available_width());
    let origin = ui.cursor().min;
    let pointer = ui.ctx().pointer_latest_pos().filter(|pos| {
        ui.clip_rect().contains(*pos)
            && ui.rect_contains_pointer(ui.clip_rect())
            && !grid_art.is_some_and(|art| art.contains(*pos))
    });
    let dragging_song = egui::DragAndDrop::has_payload_of_type::<DragTrack>(ui.ctx());
    // Nothing moves while this pane paints, whatever another pane drags.
    let reordering = (filter.is_some() || custom_order)
        && app.painting().is_none()
        && egui::DragAndDrop::has_payload_of_type::<DragEntry>(ui.ctx());
    // Over the middle of a folder's card, the card goes inside it.
    let into_folder = reordering
        .then_some(pointer)
        .flatten()
        .and_then(|pointer| grid_card_middle(pointer, origin, layout))
        .and_then(|index| folder_drop(app, ui.ctx(), entries, index));
    let reorder_slot = reordering
        .then_some(pointer)
        .flatten()
        .filter(|_| into_folder.is_none())
        .map(|pointer| grid_reorder_slot(pointer, origin, layout, entries.len()))
        .map(|slot| landing_slot(app, entries, slot));
    let rows = grid_rows(entries.len(), layout.columns, group_starts);
    let grid_id = ui.unique_id().with("library-grid");

    super::widgets::virtual_rows(ui, rows.len(), layout.row_height, |ui, row| {
        let (start, end) = rows[row];
        if group_starts.contains(&start) {
            let top = ui.cursor().top();
            group_line(ui, &palette, ui.max_rect().x_range(), top);
        }
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            for index in start..end {
                let entry = &entries[index];
                let entry_id = (
                    entry.ordering_key(),
                    entry.liked,
                    entry.folder.as_ref().map(|(id, _, _)| id.as_str()),
                );
                ui.scope_builder(egui::UiBuilder::new().id(grid_id.with(entry_id)), |ui| {
                    let active = entry.folder.is_none() && entry.page == current_page;
                    let playing_here = entry_is_playing_context(entry, playing_context.as_deref());
                    let playing = context_playing && playing_here;
                    let pinned = pins.iter().any(|key| key == entry.ordering_key());
                    let droppable = entry.liked || entry.editable;
                    let (rect, response) = ui.allocate_exact_size(
                        vec2(layout.card_width, layout.card_height),
                        super::widgets::row_sense(),
                    );
                    response.widget_info(|| {
                        egui::WidgetInfo::selected(
                            egui::WidgetType::Button,
                            ui.is_enabled(),
                            active,
                            if let Some((_, collapsed, _)) = &entry.folder {
                                app.locale.folder_state_label(&entry.name, *collapsed)
                            } else {
                                entry.name.clone()
                            },
                        )
                    });
                    let cover_rect = Rect::from_min_size(
                        rect.min + Vec2::splat(LIBRARY_ITEM_PADDING),
                        Vec2::splat(layout.card_width - LIBRARY_ITEM_PADDING * 2.0),
                    );
                    let mut cover_took_click = false;
                    if ui.is_rect_visible(rect) {
                        if active {
                            ui.painter()
                                .rect_filled(rect, CornerRadius::same(6), palette.surface);
                        } else if response.hovered() {
                            ui.painter().rect_filled(
                                rect,
                                CornerRadius::same(6),
                                palette.surface_hover.gamma_multiply(0.6),
                            );
                        }
                        if entry.liked {
                            liked_cover(ui, cover_rect, 6.0);
                        } else if entry.page == Page::LocalFiles {
                            local_files_cover(ui, &palette, cover_rect, 6.0);
                        } else if let Some((folder_id, _, _)) = &entry.folder
                            && let Some(uri) = pictures.get(folder_id)
                            && super::widgets::paint_picture(
                                ui.painter(),
                                uri,
                                cover_rect,
                                6.0,
                                1.0,
                            )
                        {
                            // The folder's picture fills the card (round
                            // 182), and its colour, if it has one, is a bar
                            // at the edge, as a playlist's is.
                            if let Some(colour) = colours.get(folder_id).copied() {
                                ui.painter().rect_filled(
                                    Rect::from_center_size(
                                        pos2(rect.left() + 2.0, cover_rect.center().y),
                                        vec2(3.0, cover_rect.height() * 0.6),
                                    ),
                                    CornerRadius::same(2),
                                    colour,
                                );
                            }
                        } else if let Some((folder_id, _, _)) = &entry.folder {
                            let colour = colours.get(folder_id).copied();
                            ui.painter().rect_filled(
                                cover_rect,
                                CornerRadius::same(6),
                                colour.map_or(palette.surface, |colour| colour.gamma_multiply(0.2)),
                            );
                            Icon::Library
                                .image(
                                    colour.unwrap_or(palette.secondary),
                                    layout.card_width * 0.3,
                                )
                                .paint_at(
                                    ui,
                                    Rect::from_center_size(
                                        cover_rect.center(),
                                        Vec2::splat(layout.card_width * 0.3),
                                    ),
                                );
                        } else {
                            // A playlist with a colour of its own: a bar at
                            // the card's edge, as its row has.
                            if let Some(colour) = colours.get(entry.uri()).copied() {
                                ui.painter().rect_filled(
                                    Rect::from_center_size(
                                        pos2(rect.left() + 2.0, cover_rect.center().y),
                                        vec2(3.0, cover_rect.height() * 0.6),
                                    ),
                                    CornerRadius::same(2),
                                    colour,
                                );
                            }
                            super::widgets::paint_cover(
                                ui,
                                &palette,
                                entry.grid_image.as_deref().or(entry.image.as_deref()),
                                cover_rect,
                                if entry.round {
                                    layout.card_width / 2.0
                                } else {
                                    6.0
                                },
                                if entry.round { Icon::User } else { Icon::Music },
                                Some(app.backend.art()),
                            );
                        }

                        if app.painting().is_none() {
                            cover_took_click = grid_play_button(
                                app,
                                ui,
                                entry,
                                cover_rect,
                                &response,
                                playing_here,
                            );
                        }

                        let text_left = rect.left() + LIBRARY_ITEM_PADDING;
                        let text_width = (rect.width() - LIBRARY_ITEM_PADDING * 2.0).max(0.0);
                        paint_grid_text(
                            ui,
                            Rect::from_min_size(
                                pos2(text_left, cover_rect.bottom() + 4.0),
                                vec2(text_width, 18.0),
                            ),
                            &entry.name,
                            theme::medium(13.5),
                            if playing {
                                palette.accent
                            } else {
                                palette.text
                            },
                        );
                        paint_grid_text(
                            ui,
                            Rect::from_min_size(
                                pos2(text_left, cover_rect.bottom() + 23.0),
                                vec2(text_width, 17.0),
                            ),
                            &entry.grid_subtitle,
                            theme::regular(12.0),
                            palette.secondary,
                        );

                        if pinned {
                            let pin_rect = grid_pin_rect(cover_rect);
                            ui.painter().circle_filled(
                                pin_rect.center(),
                                pin_rect.width() / 2.0,
                                egui::Color32::from_black_alpha(170),
                            );
                            Icon::Pin.image(egui::Color32::WHITE, 12.0).paint_at(
                                ui,
                                Rect::from_center_size(pin_rect.center(), Vec2::splat(12.0)),
                            );
                        }
                        if dragging_song && !droppable {
                            ui.painter().rect_filled(
                                rect,
                                CornerRadius::same(6),
                                palette.panel.gamma_multiply(0.5),
                            );
                        } else if dragging_song
                            && droppable
                            && pointer.is_some_and(|pos| rect.contains(pos))
                            || into_folder.as_ref().is_some_and(|(at, _)| *at == index)
                        {
                            ui.painter().rect_stroke(
                                cover_rect,
                                CornerRadius::same(6),
                                egui::Stroke::new(2.0, palette.accent),
                                egui::StrokeKind::Inside,
                            );
                        }
                        if reorder_slot == Some(index) {
                            ui.painter().vline(
                                rect.left(),
                                rect.y_range(),
                                egui::Stroke::new(2.0, palette.accent),
                            );
                        }
                        if index + 1 == entries.len() && reorder_slot == Some(entries.len()) {
                            ui.painter().vline(
                                rect.right(),
                                rect.y_range(),
                                egui::Stroke::new(2.0, palette.accent),
                            );
                        }
                    }

                    finish_entry_interaction(
                        app,
                        ui,
                        &response,
                        entry,
                        cover_took_click,
                        custom_order,
                        pointer.is_some(),
                    );
                });
            }
        });
    });

    if let Some((_, action)) = into_folder
        && ui.input(|input| input.pointer.button_released(egui::PointerButton::Primary))
        && egui::DragAndDrop::take_payload::<DragEntry>(ui.ctx()).is_some()
    {
        app.actions.push(action);
    }
    if let Some(slot) = reorder_slot
        && ui.input(|input| input.pointer.button_released(egui::PointerButton::Primary))
        && let Some(drag) = egui::DragAndDrop::take_payload::<DragEntry>(ui.ctx())
    {
        if custom_order {
            drop_custom_row(app, entries, slot, &drag.uri);
        } else if filter == Some(Filter::Playlists) {
            drop_playlist_row(app, entries, pinned_rows, slot, &drag.uri);
        } else {
            drop_row(app, entries, pinned_rows, slot, &drag.uri);
        }
    }
}

/// `band`: the menu of a folder's band on the map, rather than of a row
/// or a node.
fn entry_menu(
    app: &mut App,
    response: &egui::Response,
    entry: &Entry,
    custom_order: bool,
    band: bool,
) {
    if !entry.uri.is_empty() {
        let owned_playlist = entry
            .owned
            .then_some(entry.playlist_index)
            .flatten()
            .and_then(|index| {
                app.library
                    .playlists
                    .get()
                    .and_then(|list| list.get(index))
                    .cloned()
            });
        egui::Popup::context_menu(response)
            .frame(super::widgets::menu_frame(&app.palette))
            .show(|ui| {
                super::widgets::menu_items_for(
                    ui,
                    app,
                    &entry.uri,
                    &entry.name,
                    owned_playlist.as_ref(),
                    false,
                );
                library_row_items(app, ui, &entry.uri, entry.ordering_key());
                if super::item_colour::takes_colour(&entry.uri) {
                    super::item_colour::menu_item(
                        app,
                        ui,
                        response,
                        entry.uri.clone(),
                        &entry.name,
                        band,
                    );
                }
                if custom_order
                    && super::widgets::menu_item(
                        ui,
                        &app.palette,
                        Some(Icon::Clock),
                        &gettext(app.locale, "Sort by recently played"),
                    )
                {
                    app.actions.push(Action::SetLibrarySort {
                        shelf: Filter::Playlists,
                        sort: LibrarySort::RecentlyPlayed,
                    });
                }
            });
    } else if entry.liked {
        egui::Popup::context_menu(response)
            .frame(super::widgets::menu_frame(&app.palette))
            .show(|ui| {
                // The same width as every other menu; without it the menu
                // stretches as wide as the window.
                ui.set_min_width(200.0);
                ui.set_max_width(300.0);
                if super::widgets::menu_item(
                    ui,
                    &app.palette,
                    Some(Icon::Play),
                    &gettext(app.locale, "Play"),
                ) && let Some(user) = &app.user
                {
                    app.actions.push(Action::PlayContext {
                        uri: crate::link::liked_songs_uri(&user.id),
                        offset_uri: None,
                        offset_index: None,
                    });
                }
                super::widgets::open_in_library_pane_item(ui, app, &Page::LikedSongs);
                move_to_folder_menu(app, ui, &Row::Playlist(entry.ordering_key().to_string()));
                pin_menu(app, ui, entry.ordering_key());
            });
    } else if entry.ordering_key() == crate::library_tree::LOCAL_FILES_KEY
        && custom_order_shown(app)
    {
        egui::Popup::context_menu(response)
            .frame(super::widgets::menu_frame(&app.palette))
            .show(|ui| {
                ui.set_min_width(200.0);
                ui.set_max_width(300.0);
                move_to_folder_menu(app, ui, &Row::Playlist(entry.ordering_key().to_string()));
            });
    } else if let Some((id, _, _)) = &entry.folder {
        // Color… whether or not the tree may change; the rest only where
        // it may.
        let editable = tree_editable(app);
        let palette = app.palette;
        let locale = app.locale;
        // The row shows "Folder" for a folder with no name; the dialog
        // starts from the name Spotify really holds.
        let local = custom_order_shown(app);
        let held = app
            .shown_tree()
            .iter()
            .find_map(|row| match row {
                RootlistEntry::FolderStart { id: found, name } if found == id => Some(name.clone()),
                _ => None,
            })
            .unwrap_or_default();
        egui::Popup::context_menu(response)
            .frame(super::widgets::menu_frame(&palette))
            .show(|ui| {
                ui.set_min_width(200.0);
                ui.set_max_width(300.0);
                if !editable {
                    super::item_colour::menu_item(
                        app,
                        ui,
                        response,
                        super::item_colour::folder_key(id),
                        &entry.name,
                        band,
                    );
                    picture_menu(app, ui, id);
                    return;
                }
                if super::widgets::menu_item(
                    ui,
                    &palette,
                    Some(Icon::Pencil),
                    &gettext(locale, "Rename"),
                ) {
                    app.actions.push(Action::ShowDialog(Dialog::NameFolder {
                        id: Some(id.clone()),
                        name: held.clone(),
                        place: Place::Start,
                        adopt: None,
                        local,
                    }));
                }
                new_playlist_here(app, ui, id, local);
                if super::widgets::menu_item(
                    ui,
                    &palette,
                    Some(Icon::Plus),
                    &gettext(locale, "New folder inside"),
                ) {
                    app.actions.push(Action::ShowDialog(new_folder(
                        Place::InFolder(id.clone()),
                        None,
                        local,
                    )));
                }
                super::item_colour::menu_item(
                    app,
                    ui,
                    response,
                    super::item_colour::folder_key(id),
                    &entry.name,
                    band,
                );
                picture_menu(app, ui, id);
                move_to_folder_menu(app, ui, &Row::Folder(id.clone()));
                if !local
                    && app.pins_synced()
                    && crate::folders::parent(&app.rootlist, &Row::Folder(id.clone())).is_none()
                    && let Some(key) = &entry.pin_key
                {
                    pin_menu(app, ui, key);
                }
                if super::widgets::menu_item(
                    ui,
                    &palette,
                    Some(Icon::Trash),
                    &gettext(locale, "Remove folder"),
                ) {
                    app.actions
                        .push(Action::ShowDialog(Dialog::ConfirmRemoveFolder {
                            id: id.clone(),
                            name: entry.name.clone(),
                            local,
                        }));
                }
            });
    }
}

/// Picture… and, when the folder has one, Remove picture (round 182). A
/// picture is the user's own and stays on this computer, so these show
/// whether or not the tree may change. A phone has no file chooser, so
/// Picture… is not offered there; a picture set elsewhere still shows. Nor
/// is it for a folder whose id is too long to name a picture's file.
fn picture_menu(app: &mut App, ui: &mut egui::Ui, folder: &str) {
    let palette = app.palette;
    if !cfg!(target_os = "android") && crate::folder_pictures::file_name(folder).is_some() {
        // Translators: In a folder's menu: opens a file chooser to give the
        // folder a picture of the user's own, kept on this computer.
        let label = gettext(app.locale, "Picture…");
        if super::widgets::menu_item(ui, &palette, Some(Icon::Image), &label) {
            app.actions
                .push(Action::ChooseFolderPicture(folder.to_string()));
        }
    }
    if app.folder_pictures.has(folder) {
        // Translators: In a folder's menu: takes away the picture the user
        // gave the folder.
        let label = gettext(app.locale, "Remove picture");
        if super::widgets::menu_item(ui, &palette, Some(Icon::X), &label) {
            app.actions
                .push(Action::RemoveFolderPicture(folder.to_string()));
        }
    }
}

/// The menu a right click opens on the map: what the thing's own row in the
/// Library offers, or, on the Library itself, a new playlist or folder.
/// `band`: opened on a folder's band rather than its node.
pub(crate) fn map_menu(
    app: &mut App,
    response: &egui::Response,
    entry: Option<&Entry>,
    band: bool,
) {
    if let Some(entry) = entry {
        entry_menu(app, response, entry, false, band);
        return;
    }
    let palette = app.palette;
    let locale = app.locale;
    egui::Popup::context_menu(response)
        .frame(super::widgets::menu_frame(&palette))
        .show(|ui| {
            ui.set_min_width(200.0);
            ui.set_max_width(300.0);
            if super::widgets::menu_item(
                ui,
                &palette,
                Some(Icon::ListMusic),
                &gettext(locale, "Playlist"),
            ) {
                app.actions.push(Action::ShowDialog(Dialog::CreatePlaylist {
                    name: String::new(),
                    public: false,
                    add_uris: Vec::new(),
                    into: None,
                }));
            }
            if app.folders_editable()
                && super::widgets::menu_item(
                    ui,
                    &palette,
                    Some(Icon::Library),
                    &gettext(locale, "Folder"),
                )
            {
                // The Library's own: at its top, whatever folder is open.
                app.actions
                    .push(Action::ShowDialog(new_folder(Place::Start, None, false)));
            }
        });
}

/// The dialog that names a new folder at `place`, taking in `adopt`, in
/// the custom order's own tree when `local`.
fn new_folder(place: Place, adopt: Option<String>, local: bool) -> Dialog {
    Dialog::NameFolder {
        id: None,
        name: String::new(),
        place,
        adopt,
        local,
    }
}

/// Where a playlist or folder can go: into any other folder, out of the
/// one it is in, or, for a playlist, into a new folder made where it is.
/// A folder never goes into itself or a folder inside it.
/// Where a row can be moved from its menu: out of its folder, to just past
/// it, when it is in one, and into each folder by id, name and depth. A
/// folder is never offered itself, a folder inside it, or the folder it is
/// already in. `None` when the row is not in the tree.
pub(crate) fn folder_targets(
    rows: &[RootlistEntry],
    row: &Row,
) -> Option<(Option<Place>, Vec<crate::folders::Folder>)> {
    let present = match row {
        Row::Playlist(uri) => rows
            .iter()
            .any(|held| matches!(held, RootlistEntry::Playlist(held) if held == uri)),
        Row::Folder(id) => crate::folders::folder_span(rows, id).is_some(),
    };
    if !present {
        return None;
    }
    let parent = crate::folders::parent(rows, row);
    let out = crate::folders::out_of_folder(rows, row);
    let targets = crate::folders::folders(rows)
        .into_iter()
        .filter(|folder| Some(&folder.id) != parent.as_ref())
        .filter(|folder| match row {
            Row::Folder(moving) => !crate::folders::within(rows, &folder.id, moving),
            Row::Playlist(_) => true,
        })
        .collect();
    Some((out, targets))
}

/// Whether `uri` is in the Library, as a row it shows: a playlist in its
/// tree, or an album, artist or show saved there.
pub(crate) fn in_library(app: &App, uri: &str) -> bool {
    if uri.starts_with("spotify:playlist:") {
        app.shown_tree()
            .iter()
            .any(|row| matches!(row, crate::player::RootlistEntry::Playlist(held) if held == uri))
    } else {
        app.is_saved(uri) == Some(true)
    }
}

/// What a Library row's menu offers about its place in the Library, for
/// `uri`, whose row is ordered and pinned by `key`: Move to folder, and Pin,
/// which Spotify allows nothing inside a folder (one already pinned can
/// still be unpinned).
pub(crate) fn library_row_items(app: &mut App, ui: &mut egui::Ui, uri: &str, key: &str) {
    // A playlist inside a folder offers to make another beside it.
    if tree_editable(app)
        && let Some(folder) = crate::folders::parent(app.shown_tree(), &Row::Playlist(key.into()))
    {
        let local = custom_order_shown(app);
        new_playlist_here(app, ui, &folder, local);
        if super::widgets::menu_item(
            ui,
            &app.palette,
            Some(Icon::Library),
            &gettext(app.locale, "New folder here"),
        ) {
            app.actions.push(Action::ShowDialog(new_folder(
                Place::InFolder(folder),
                None,
                local,
            )));
        }
    }
    move_to_folder_menu(app, ui, &Row::Playlist(key.to_string()));
    let in_folder = app.pins_synced()
        && crate::folders::parent(&app.rootlist, &Row::Playlist(uri.to_string())).is_some();
    let pinned = app.library_pins().iter().any(|held| held == key);
    if !in_folder || pinned {
        pin_menu(app, ui, key);
    }
}

/// "New playlist here": the name is asked for at once, and the playlist
/// goes into `folder`, which opens to show it, while the page stays.
fn new_playlist_here(app: &mut App, ui: &mut egui::Ui, folder: &str, local: bool) {
    if super::widgets::menu_item(
        ui,
        &app.palette,
        Some(Icon::ListMusic),
        &gettext(app.locale, "New playlist here"),
    ) {
        app.actions.push(Action::ShowDialog(Dialog::CreatePlaylist {
            name: String::new(),
            public: false,
            add_uris: Vec::new(),
            into: Some(crate::folders::NewIn {
                folder: folder.to_string(),
                local,
            }),
        }));
    }
}

fn move_to_folder_menu(app: &mut App, ui: &mut egui::Ui, row: &Row) {
    if !tree_editable(app) {
        return;
    }
    let local = custom_order_shown(app);
    let Some((out, targets)) = folder_targets(app.shown_tree(), row) else {
        return;
    };
    let edit = |place: Place| match row {
        Row::Playlist(uri) => FolderEdit::MovePlaylist {
            uri: uri.clone(),
            place,
        },
        Row::Folder(id) => FolderEdit::MoveFolder {
            id: id.clone(),
            place,
        },
    };
    let palette = app.palette;
    let locale = app.locale;
    let mut chosen = None;
    let query_id = ui.make_persistent_id("move-to-folder-query");
    let opened = super::widgets::menu_submenu_with_field(
        ui,
        &palette,
        Some(Icon::Library),
        &gettext(locale, "Move to folder"),
        |ui| {
            ui.set_min_width(220.0);
            ui.set_max_width(300.0);
            // A search box over the folders, as Add to playlist has.
            let frame = ui.ctx().cumulative_frame_nr();
            let previous = ui
                .data(|data| data.get_temp::<(u64, String)>(query_id))
                .filter(|(last_frame, _)| frame.saturating_sub(*last_frame) <= 1);
            let fresh = previous.is_none();
            let mut query = previous.map(|(_, query)| query).unwrap_or_default();
            let field = super::widgets::search_field(
                ui,
                &palette,
                locale,
                ui.make_persistent_id("move-to-folder-field"),
                &mut query,
                &gettext(locale, "Search folders"),
                ui.available_width(),
            );
            if fresh {
                field.request_focus();
            }
            ui.data_mut(|data| data.insert_temp(query_id, (frame, query.clone())));
            let needle = query.trim().to_lowercase();
            if let Row::Playlist(uri) = row
                && super::widgets::menu_item(
                    ui,
                    &palette,
                    Some(Icon::Plus),
                    &gettext(locale, "New folder"),
                )
            {
                chosen = Some(Action::ShowDialog(new_folder(
                    Place::Before(Row::Playlist(uri.clone())),
                    Some(uri.clone()),
                    local,
                )));
            }
            if let Some(place) = out
                && super::widgets::menu_item(
                    ui,
                    &palette,
                    Some(Icon::ArrowLeft),
                    &gettext(locale, "Remove from folder"),
                )
            {
                chosen = Some(tree_action(app, edit(place)));
            }
            egui::ScrollArea::vertical()
                .max_height(360.0)
                .show(ui, |ui| {
                    for crate::folders::Folder { id, name, depth } in &targets {
                        let name = if name.is_empty() {
                            gettext(locale, "Folder").into_owned()
                        } else {
                            name.clone()
                        };
                        if !needle.is_empty() && !name.to_lowercase().contains(&needle) {
                            continue;
                        }
                        let depth = if needle.is_empty() { *depth } else { 0 };
                        let label = format!("{}{name}", "\u{2003}".repeat(depth));
                        if super::widgets::menu_item(ui, &palette, None, &label) {
                            chosen = Some(tree_action(app, edit(Place::InFolder(id.clone()))));
                        }
                    }
                });
            super::widgets::picker_views(ui, app, || crate::model::PickTarget::Folder(row.clone()));
            // The search box keeps the menu open while typing; a choice
            // closes it.
            if chosen.is_some() {
                ui.close();
            }
        },
    );
    if opened.is_none() {
        ui.data_mut(|data| data.remove::<(u64, String)>(query_id));
    }
    if let Some(action) = chosen {
        app.actions.push(action);
    }
}

fn pin_menu(app: &mut App, ui: &mut egui::Ui, key: &str) {
    // Pinning means nothing in an order that shows no pins, and the menus
    // can leave it out.
    if !pins_apply_here(app) || !app.settings.menu_items.pin {
        return;
    }
    let mut pins = app.library_pins();
    let pinned = pins.iter().any(|held| held == key);
    let label = if pinned {
        gettext(app.locale, "Unpin")
    } else {
        gettext(app.locale, "Pin to top")
    };
    if super::widgets::menu_item(
        ui,
        &app.palette,
        Some(if pinned { Icon::PinOff } else { Icon::Pin }),
        &label,
    ) {
        if pinned {
            pins.retain(|held| held != key);
        } else {
            pins.push(key.to_string());
        }
        app.actions.push(Action::ArrangeLibrary {
            pinned: pins,
            playlist_order: None,
        });
    }
}

/// Drops within the pin block arrange pins. Below it, a drop unpins the
/// moved row and saves the full playlist arrangement at the chosen gap.
fn drop_playlist_row(app: &mut App, entries: &[Entry], pinned_rows: usize, slot: usize, key: &str) {
    // A folder rides as its start marker; among the pins it is known by its
    // library URI.
    let folder = crate::folders::start_id(key).map(str::to_owned);
    let pin_key = match (&folder, app.user_id()) {
        (Some(id), Some(user)) => crate::pins::folder_uri(user, id),
        _ => key.to_string(),
    };
    // Pins count only where they show.
    let was_pinned = pins_apply_here(app) && app.library_pins().contains(&pin_key);
    let into_pins =
        pins_apply_here(app) && (slot < pinned_rows || (was_pinned && slot == pinned_rows));
    if !into_pins && let Some(edit) = tree_drop(app, entries, slot, key) {
        if was_pinned {
            let mut pins = app.library_pins();
            pins.retain(|held| *held != pin_key);
            app.actions.push(Action::ArrangeLibrary {
                pinned: pins,
                playlist_order: None,
            });
        }
        app.actions.push(Action::EditFolders(edit));
        return;
    }
    if folder.is_some() {
        // A folder joins the pins only where they are Spotify's, and has no
        // place in a local order.
        if into_pins && app.pins_synced() {
            drop_row(app, entries, pinned_rows, slot, &pin_key);
        }
        return;
    }
    if key != LIKED_SONGS_KEY
        && !app
            .library
            .playlists
            .get()
            .is_some_and(|playlists| playlists.iter().any(|playlist| playlist.uri == key))
    {
        return;
    }
    if into_pins {
        drop_row(app, entries, pinned_rows, slot, key);
        return;
    }
    // A drag in a sorted view arranges Sirensong custom order, which then
    // shows: the row goes before the one under the gap, a folder's row
    // included, or to the end.
    let place = entries
        .iter()
        .skip(slot)
        .find_map(|entry| match &entry.folder {
            Some((id, _, _)) => Some(Place::Before(Row::Folder(id.clone()))),
            None => {
                let held = entry.ordering_key();
                (!held.is_empty() && held != key)
                    .then(|| Place::Before(Row::Playlist(held.to_string())))
            }
        })
        .unwrap_or(Place::End);
    app.actions.push(Action::SetLibrarySort {
        shelf: Filter::Playlists,
        sort: LibrarySort::Local,
    });
    app.actions
        .push(Action::EditLibraryTree(FolderEdit::MovePlaylist {
            uri: key.to_string(),
            place,
        }));
}

/// A drop in Sirensong custom order moves the row in its own tree: before
/// the row now at the gap, in that row's folder, or to the end. Any kind
/// moves, Liked Songs and Local Files too.
fn drop_custom_row(app: &mut App, entries: &[Entry], slot: usize, key: &str) {
    let edit = tree_drop_in(app.shown_tree(), app, entries, slot, key, true);
    if let Some(edit) = edit {
        app.actions.push(Action::EditLibraryTree(edit));
    }
}

/// Whether the playlist shelf shows Spotify's own tree, folders and all,
/// so a drag there arranges the account rather than this computer. By You
/// keeps the tree, and every row it shows is a real row to drop beside.
fn shows_spotify_tree(app: &App) -> bool {
    selected_sort(app, Filter::Playlists) == LibrarySort::Spotify
        && app.library.filter.trim().is_empty()
        && app.folders_editable()
}

/// A drop in Spotify's tree moves the row on Spotify: before the row that
/// now stands at the gap, in whatever folder that row is in, or to the end
/// when nothing below belongs to the tree. `None` leaves the drop to the
/// local arrangement.
fn tree_drop(app: &App, entries: &[Entry], slot: usize, key: &str) -> Option<FolderEdit> {
    if !shows_spotify_tree(app) {
        return None;
    }
    tree_drop_in(&app.rootlist, app, entries, slot, key, false)
}

/// The move a drop at `slot` makes in `tree`. Spotify's tree (`any` off)
/// holds only playlists, so only they anchor and move; the custom order's
/// holds every kind, keyed as the rows are.
fn tree_drop_in(
    tree: &[RootlistEntry],
    app: &App,
    entries: &[Entry],
    slot: usize,
    key: &str,
    any: bool,
) -> Option<FolderEdit> {
    let in_tree = |held: &str| {
        tree.iter()
            .any(|row| matches!(row, RootlistEntry::Playlist(row) if row == held))
    };
    let key_of = |entry: &Entry| -> String {
        if any {
            entry.ordering_key().to_string()
        } else {
            entry.uri.clone()
        }
    };
    let moving = match crate::folders::start_id(key) {
        Some(id) => Row::Folder(id.to_string()),
        None if any || in_tree(key) => Row::Playlist(key.to_string()),
        None => return None,
    };
    // A folder's own rows are no place to land it: a drop among them lands
    // past them, which leaves the folder where it was.
    let span = match &moving {
        Row::Folder(id) => crate::folders::folder_span(tree, id),
        Row::Playlist(_) => None,
    };
    let own = |entry: &Entry| {
        let Some((start, end)) = span else {
            return false;
        };
        let held = key_of(entry);
        let at = match &entry.folder {
            Some((id, _, _)) => crate::folders::folder_span(tree, id).map(|(at, _)| at),
            None => tree
                .iter()
                .position(|row| matches!(row, RootlistEntry::Playlist(row) if *row == held)),
        };
        at.is_some_and(|at| (start..=end).contains(&at))
    };
    let place = entries
        .iter()
        .skip(slot)
        .filter(|entry| !own(entry))
        .find_map(|entry| match &entry.folder {
            Some((id, _, _)) => Some(Place::Before(Row::Folder(id.clone()))),
            None => {
                let held = key_of(entry);
                (!held.is_empty() && (any || (!entry.liked && in_tree(&held))) && held != key)
                    .then_some(Place::Before(Row::Playlist(held)))
            }
        })
        .unwrap_or_else(|| end_place(app));
    Some(match moving {
        Row::Playlist(uri) => FolderEdit::MovePlaylist { uri, place },
        Row::Folder(id) => FolderEdit::MoveFolder { id, place },
    })
}

/// Reorders the pin block without disturbing pins on another shelf.
fn drop_row(app: &mut App, entries: &[Entry], pinned_rows: usize, slot: usize, key: &str) {
    let mut pins = app.library_pins();
    pins.retain(|held| held != key);
    if slot <= pinned_rows {
        let anchor = entries[..pinned_rows]
            .iter()
            .skip(slot)
            .map(Entry::ordering_key)
            .find(|held| *held != key);
        let at = anchor
            .and_then(|anchor| pins.iter().position(|held| held == anchor))
            .unwrap_or(pins.len());
        pins.insert(at, key.to_string());
    }
    app.actions.push(Action::ArrangeLibrary {
        pinned: pins,
        playlist_order: None,
    });
}

/// The Local Files tile: a note on the accent colour, as Spotify's green
/// tile marks its own.
pub fn local_files_cover(ui: &egui::Ui, palette: &Palette, rect: Rect, radius: f32) {
    ui.painter()
        .rect_filled(rect, CornerRadius::same(radius as u8), palette.accent);
    let size = rect.width() * 0.42;
    Icon::Music
        .image(palette.on_accent, size)
        .paint_at(ui, Rect::from_center_size(rect.center(), Vec2::splat(size)));
}

/// The purple-to-blue Liked Songs tile.
pub fn liked_cover(ui: &egui::Ui, rect: Rect, radius: f32) {
    let texture_id = egui::Id::new("liked-cover-gradient");
    let texture = ui
        .data(|data| data.get_temp::<egui::TextureHandle>(texture_id))
        .unwrap_or_else(|| {
            let size = 64;
            let lerp = |a: u8, b: u8, t: f32| (a as f32 + (b as f32 - a as f32) * t) as u8;
            let top_left = [0x45, 0x0a, 0xf5];
            let top_right = [0x6a, 0x3a, 0xe8];
            let bottom_left = [0x8e, 0x9f, 0xe5];
            let bottom_right = [0xc4, 0xef, 0xd9];
            let pixels = (0..size)
                .flat_map(|y| {
                    let y = y as f32 / (size - 1) as f32;
                    (0..size).map(move |x| {
                        let x = x as f32 / (size - 1) as f32;
                        egui::Color32::from_rgb(
                            lerp(
                                lerp(top_left[0], top_right[0], x),
                                lerp(bottom_left[0], bottom_right[0], x),
                                y,
                            ),
                            lerp(
                                lerp(top_left[1], top_right[1], x),
                                lerp(bottom_left[1], bottom_right[1], x),
                                y,
                            ),
                            lerp(
                                lerp(top_left[2], top_right[2], x),
                                lerp(bottom_left[2], bottom_right[2], x),
                                y,
                            ),
                        )
                    })
                })
                .collect();
            let texture = ui.ctx().load_texture(
                "liked-cover-gradient",
                egui::ColorImage::new([size, size], pixels),
                egui::TextureOptions::LINEAR,
            );
            ui.data_mut(|data| data.insert_temp(texture_id, texture.clone()));
            texture
        });
    egui::Image::new(&texture)
        .corner_radius(CornerRadius::same(radius.min(127.0) as u8))
        .paint_at(ui, rect);
    let size = rect.width() * 0.45;
    let icon_rect = Rect::from_center_size(rect.center(), Vec2::splat(size));
    Icon::HeartFilled
        .image(egui::Color32::WHITE, size)
        .paint_at(ui, icon_rect);
}

#[cfg(all(test, feature = "demo"))]
mod ordering_tests {
    use super::*;
    use crate::api::models::Playlist;
    use crate::settings::Settings;

    const TEST_ART: EntryArt = EntryArt { row: 64, grid: 300 };

    /// Create an isolated demo application with deliberately nonalphabetical rows
    /// and known recent plays so ordering tests can distinguish each sort mode.
    fn app(name: &str) -> App {
        let root =
            std::env::temp_dir().join(format!("spotifast-order-{name}-{}", std::process::id()));
        let mut app = App::new(
            &crate::backend::Waker::default(),
            crate::paths::AppDirs {
                config: root.join("config"),
                state: root.join("state"),
                cache: root.join("cache"),
            },
            Settings::default(),
            crate::app::AppOptions {
                media_controls: false,
                restore_sign_in: false,
                tray: false,
                autostart: false,
            },
        );
        crate::demo::populate(&mut app);
        app.library.playlists = Loadable::Loaded(
            [
                ("a", "Zebra"),
                ("b", "Alpha"),
                ("c", "alpha"),
                ("d", "Beta"),
            ]
            .into_iter()
            .map(|(id, name)| Playlist {
                id: id.into(),
                name: name.into(),
                uri: format!("spotify:playlist:{id}"),
                ..Default::default()
            })
            .collect(),
        );
        app.recent_contexts = vec![uri("d"), uri("a")];
        app
    }

    /// Drain queued UI actions through the real handler before checking the
    /// resulting saved order, pin state, or filter preference.
    fn apply_actions(app: &mut App) {
        for action in std::mem::take(&mut app.actions) {
            app.apply(action, &egui::Context::default());
        }
    }

    /// Give a fixture playlist the same URI key used by rootlist order and pins.
    fn uri(id: &str) -> String {
        format!("spotify:playlist:{id}")
    }

    /// Project every fixture playlist as a flat row, retaining its library index
    /// and leaving ownership and edit permissions disabled for ordering-only tests.
    fn rows(app: &App) -> Vec<Entry> {
        app.library
            .playlists
            .get()
            .unwrap()
            .iter()
            .enumerate()
            .map(|(index, playlist)| {
                playlist_entry(Locale::English, playlist, index, "", false, 0, TEST_ART)
            })
            .collect()
    }

    /// Extract compact playlist IDs in display order for assertions.
    /// Liked Songs has an empty URI, so its position is represented by an empty ID.
    fn ids(entries: &[Entry]) -> Vec<&str> {
        entries
            .iter()
            .map(|entry| entry.uri.rsplit(':').next().unwrap())
            .collect()
    }

    /// Build a mixed library with two owned playlists, a foreign collaborative
    /// playlist, and an unknown owner, retaining their original library indices.
    fn ownership_app(name: &str) -> App {
        let mut app = app(name);
        let id = app.user_id().unwrap().to_string();
        let playlists = app.library.playlists.get_mut().unwrap();
        playlists[0].owner.id = Some(id.clone());
        playlists[1].owner.id = Some("someone-else".into());
        playlists[1].collaborative = true;
        playlists[2].owner.id = Some(id);
        // The last playlist has no known owner.
        app
    }

    /// Run the production playlist projection and ordering together so assertions
    /// observe the same filtered, sorted, and pinned rows as the sidebar.
    fn projected(app: &App, needle: &str) -> Vec<Entry> {
        let mut entries = Vec::new();
        playlist_rows(
            app,
            selected_sort(app, Filter::Playlists),
            needle,
            &mut entries,
        );
        order_entries(
            app,
            Filter::Playlists,
            selected_sort(app, Filter::Playlists),
            &mut entries,
        );
        entries
    }

    /// Verify that ownership filtering composes with search and pins while
    /// retaining source indices, sort selection, and the saved local arrangement.
    #[test]
    fn by_you_uses_account_ownership_and_composes_with_search_sort_and_pins() {
        let mut app = ownership_app("by-you");
        app.settings.sidebar_order = [uri("b"), uri("c"), uri("a"), uri("d")].to_vec();
        app.settings.pinned_contexts = [uri("b"), uri("a")].to_vec();
        app.apply(Action::SetLibraryByYou(true), &egui::Context::default());
        let entries = projected(&app, "");
        assert!(entries.iter().any(|entry| entry.liked));
        assert_eq!(
            ids(&entries)
                .into_iter()
                .filter(|id| !id.is_empty())
                .collect::<Vec<_>>(),
            ["a", "c"]
        );
        assert_eq!(
            entries
                .iter()
                .find(|entry| entry.uri == uri("c"))
                .unwrap()
                .playlist_index,
            Some(2)
        );
        assert_eq!(ids(&projected(&app, "alpha")), ["c"]);
        assert!(projected(&app, "no match").is_empty());
        app.settings
            .library_sort
            .insert(Filter::Playlists, LibrarySort::Name);
        assert_eq!(ids(&projected(&app, "alpha")), ["c"]);
        app.settings.pinned_contexts.clear();
        let named = projected(&app, "");
        assert_eq!(
            named
                .iter()
                .filter(|entry| !entry.liked)
                .map(|entry| entry.uri.as_str())
                .collect::<Vec<_>>(),
            [uri("c"), uri("a")]
        );
        app.apply(Action::SetLibraryByYou(false), &egui::Context::default());
        assert_eq!(projected(&app, "").len(), 5);
        assert_eq!(
            app.settings.sidebar_order,
            [uri("b"), uri("c"), uri("a"), uri("d")]
        );
        assert_eq!(selected_sort(&app, Filter::Playlists), LibrarySort::Name);
        app.backend.shutdown();
    }

    /// Ensure changing accounts reevaluates ownership and that missing or empty
    /// account identities never match playlists whose owners are unknown.
    #[test]
    fn by_you_rechecks_ownership_after_account_changes_and_keeps_missing_owners_out() {
        let mut app = ownership_app("by-you-account");
        app.settings.library_by_you = true;
        app.user.as_mut().unwrap().id = "someone-else".into();
        assert_eq!(ids(&projected(&app, "alpha")), ["b"]);
        app.user = None;
        assert!(projected(&app, "").iter().all(|entry| entry.liked));
        app.library.playlists.get_mut().unwrap()[3].owner.id = Some(String::new());
        assert!(projected(&app, "beta").is_empty());
        app.backend.shutdown();
    }

    /// By You keeps Spotify's tree: folders stay, rolled up or open as they
    /// were, holding only the account's own playlists, and a folder with
    /// none of them leaves the view; an empty folder stays. Turning it off
    /// restores the full tree without touching which folders are rolled up.
    #[test]
    fn by_you_keeps_folders_as_they_were_and_drops_those_with_none_of_its_own() {
        use crate::player::RootlistEntry::{FolderEnd, FolderStart, Playlist};
        let mut app = ownership_app("by-you-folders");
        let folder = |id: &str| FolderStart {
            id: id.into(),
            name: id.into(),
        };
        // a and c are the account's own; b is someone else's.
        app.rootlist = vec![
            folder("mine"),
            Playlist(uri("a")),
            Playlist(uri("b")),
            FolderEnd,
            folder("theirs"),
            Playlist(uri("b")),
            FolderEnd,
            folder("rolled"),
            Playlist(uri("c")),
            FolderEnd,
            folder("empty"),
            FolderEnd,
        ];
        app.collapsed_folders = vec!["rolled".into()];
        app.settings.liked_songs_pinned = false;
        app.settings
            .library_sort
            .insert(Filter::Playlists, LibrarySort::Spotify);
        let folders = |entries: &[Entry]| {
            entries
                .iter()
                .filter_map(|entry| entry.folder.as_ref())
                .map(|(id, collapsed, count)| (id.clone(), *collapsed, *count))
                .collect::<Vec<_>>()
        };

        app.settings.library_by_you = true;
        let entries = projected(&app, "");
        assert_eq!(
            folders(&entries),
            [
                ("mine".to_string(), false, 1),
                ("rolled".to_string(), true, 1),
                ("empty".to_string(), false, 0)
            ]
        );
        // a shows inside its open folder; c stays inside the rolled-up one.
        let a = entries.iter().find(|entry| entry.uri == uri("a")).unwrap();
        assert_eq!(a.depth, 1);
        assert!(!entries.iter().any(|entry| entry.uri == uri("b")));
        assert!(!entries.iter().any(|entry| entry.uri == uri("c")));

        // Opening the folder under the filter shows what it holds.
        app.collapsed_folders.clear();
        assert!(
            projected(&app, "")
                .iter()
                .any(|entry| entry.uri == uri("c") && entry.depth == 1)
        );
        app.collapsed_folders = vec!["rolled".into()];

        app.settings.library_by_you = false;
        assert_eq!(
            folders(&projected(&app, "")),
            [
                ("mine".to_string(), false, 2),
                ("theirs".to_string(), false, 1),
                ("rolled".to_string(), true, 1),
                ("empty".to_string(), false, 0)
            ]
        );
        assert_eq!(app.collapsed_folders, ["rolled"]);
        // The map lists the empty folder as well, both with By You and without.
        let empty_listed = |app: &App| {
            map_rows(app)
                .iter()
                .any(|row| row.key == "folder:empty" && row.listed)
        };
        assert!(empty_listed(&app));
        app.settings.library_by_you = true;
        assert!(empty_listed(&app));
        app.backend.shutdown();
    }

    /// Name order keeps folders too, and By You keeps them there as it does
    /// in Spotify's order: rolled up or open as they were, holding only the
    /// account's own playlists, a folder without any of them left out.
    #[test]
    fn by_you_keeps_folders_in_name_order() {
        use crate::player::RootlistEntry::{FolderEnd, FolderStart, Playlist};
        let mut app = ownership_app("by-you-name-folders");
        let folder = |id: &str| FolderStart {
            id: id.into(),
            name: id.into(),
        };
        // a ("Zebra") and c are the account's own; b is someone else's.
        app.rootlist = vec![
            folder("mine"),
            Playlist(uri("a")),
            Playlist(uri("b")),
            FolderEnd,
            folder("theirs"),
            Playlist(uri("b")),
            FolderEnd,
            folder("rolled"),
            Playlist(uri("c")),
            FolderEnd,
        ];
        app.collapsed_folders = vec!["rolled".into()];
        app.settings.liked_songs_pinned = false;
        app.settings.library_by_you = true;
        app.settings
            .library_sort
            .insert(Filter::Playlists, LibrarySort::Name);
        // Name, depth, and for a folder whether it is rolled up and its count.
        type Row = (String, u8, Option<(bool, usize)>);
        let rows: Vec<Row> = projected(&app, "")
            .iter()
            .map(|entry| {
                (
                    entry.name.clone(),
                    entry.depth,
                    entry
                        .folder
                        .as_ref()
                        .map(|(_, collapsed, count)| (*collapsed, *count)),
                )
            })
            .collect();
        assert_eq!(
            rows,
            [
                ("Liked Songs".to_string(), 0, None),
                ("mine".to_string(), 0, Some((false, 1))),
                ("Zebra".to_string(), 1, None),
                ("rolled".to_string(), 0, Some((true, 1))),
            ]
        );
        app.backend.shutdown();
    }

    /// Verify indexed Spotify ordering uses the first duplicate rootlist entry,
    /// keeps unlisted playlists visible, and applies pins without rewriting data.
    #[test]
    fn by_you_spotify_order_keeps_first_occurrences_missing_rows_and_pins() {
        use crate::player::RootlistEntry;
        let mut app = ownership_app("by-you-rootlist-index");
        let owner = app.user_id().unwrap().to_string();
        app.library.playlists.get_mut().unwrap()[3].owner.id = Some(owner);
        app.settings.library_by_you = true;
        app.settings.liked_songs_pinned = false;
        app.settings
            .library_sort
            .insert(Filter::Playlists, LibrarySort::Spotify);
        app.rootlist = vec![
            RootlistEntry::FolderStart {
                id: "folder".into(),
                name: "Folder".into(),
            },
            RootlistEntry::Playlist(uri("c")),
            RootlistEntry::Playlist(uri("b")),
            RootlistEntry::FolderEnd,
            RootlistEntry::Playlist(uri("a")),
            RootlistEntry::Playlist(uri("c")),
        ];
        let rootlist = app.rootlist.clone();
        // The folder stays, holding the account's c; b is someone else's.
        // Liked Songs leads, as in Spotify's custom order.
        assert_eq!(ids(&projected(&app, "")), ["", "", "c", "a", "d"]);
        app.settings.pinned_contexts = vec![uri("a")];
        assert_eq!(ids(&projected(&app, "")), ["a", "", "", "c", "d"]);
        assert_eq!(app.rootlist, rootlist);
        assert_eq!(
            app.library
                .playlists
                .get()
                .unwrap()
                .iter()
                .map(|p| p.id.as_str())
                .collect::<Vec<_>>(),
            ["a", "b", "c", "d"]
        );
        app.backend.shutdown();
    }

    /// Check that pre-filter settings load with By You disabled and an enabled
    /// preference survives serialization without requiring a settings migration.
    #[test]
    fn by_you_defaults_off_in_older_settings_and_round_trips() {
        let mut settings: Settings = serde_json::from_str("{}").unwrap();
        assert!(!settings.library_by_you);
        settings.library_by_you = true;
        let restored: Settings =
            serde_json::from_str(&serde_json::to_string(&settings).unwrap()).unwrap();
        assert!(restored.library_by_you);
    }

    #[test]
    fn grid_cards_use_smaller_art_than_page_headers() {
        let images = [64, 300, 640]
            .map(|width| crate::api::models::Image {
                url: width.to_string(),
                width: Some(width),
                height: Some(width),
            })
            .to_vec();
        let playlist = Playlist {
            images: images.clone(),
            ..Default::default()
        };
        let entry = playlist_entry(Locale::English, &playlist, 0, "", false, 0, TEST_ART);
        assert_eq!(entry.image.as_deref(), Some("64"));
        assert_eq!(entry.grid_image.as_deref(), Some("300"));
        assert_eq!(crate::api::models::pick_image(&images, 640), Some("640"));
    }

    #[test]
    fn library_grid_adds_columns_as_the_sidebar_grows() {
        let narrow = grid_layout(230.0);
        let medium = grid_layout(360.0);
        let wide = grid_layout(500.0);
        assert_eq!(narrow.columns, 2);
        assert_eq!(medium.columns, 3);
        assert_eq!(wide.columns, 4);
        for (width, layout) in [(230.0, narrow), (360.0, medium), (500.0, wide)] {
            let filled = layout.card_width * layout.columns as f32;
            assert!((filled - width).abs() < f32::EPSILON);
        }
    }

    #[test]
    fn grid_pin_and_play_controls_keep_opposite_corners() {
        let cover = Rect::from_min_size(pos2(10.0, 20.0), Vec2::splat(GRID_MIN_CARD_WIDTH));
        let pin = grid_pin_rect(cover);
        let play = grid_play_rect(cover);
        assert!(pin.center().x < cover.center().x && pin.center().y < cover.center().y);
        assert!(play.center().x > cover.center().x && play.center().y > cover.center().y);
        assert!(!pin.intersects(play));
    }

    #[test]
    fn grid_drop_positions_follow_visual_row_order() {
        let layout = grid_layout(360.0);
        let origin = pos2(20.0, 40.0);
        assert_eq!(grid_reorder_slot(pos2(21.0, 41.0), origin, layout, 8), 0);
        assert_eq!(
            grid_reorder_slot(
                pos2(origin.x + layout.card_width, origin.y + 1.0),
                origin,
                layout,
                8,
            ),
            1
        );
        assert_eq!(
            grid_reorder_slot(
                pos2(origin.x + 1.0, origin.y + layout.row_height + 1.0),
                origin,
                layout,
                8,
            ),
            3
        );
    }

    /// Pins show, and can be changed, only in Spotify's order, with
    /// playlists listed alone.
    #[test]
    fn pins_show_only_in_spotifys_order() {
        let mut app = app("pins-where");
        app.settings.pinned_contexts = vec![uri("a")];
        for (sort, shown) in [
            (LibrarySort::RecentlyPlayed, false),
            (LibrarySort::Name, false),
            (LibrarySort::Local, false),
            (LibrarySort::Spotify, true),
        ] {
            app.settings.library_sort.insert(Filter::Playlists, sort);
            assert_eq!(pins_apply_here(&app), shown, "{sort:?}");
            assert_eq!(shown_pins(&app).contains(&uri("a")), shown, "{sort:?}");
        }
        app.settings.library_kinds = vec![Filter::Playlists, Filter::Albums];
        assert!(shown_pins(&app).is_empty(), "several kinds list no pins");
        app.backend.shutdown();
    }

    /// Sorted by name or by recent plays, pins stay where the order puts
    /// them; only Spotify's order and the custom order lift them.
    #[test]
    fn name_and_recent_sorts_show_no_pins_and_do_not_rewrite_library_data() {
        let mut app = app("sorts");
        let mut entries = rows(&app);
        order_entries(
            &app,
            Filter::Playlists,
            LibrarySort::RecentlyPlayed,
            &mut entries,
        );
        assert_eq!(ids(&entries), ["d", "a", "b", "c"]);
        order_entries(&app, Filter::Playlists, LibrarySort::Name, &mut entries);
        assert_eq!(ids(&entries), ["b", "c", "d", "a"]);
        app.settings.pinned_contexts = vec![uri("a")];
        order_entries(&app, Filter::Playlists, LibrarySort::Name, &mut entries);
        assert_eq!(ids(&entries), ["b", "c", "d", "a"]);
        order_entries(&app, Filter::Playlists, LibrarySort::Spotify, &mut entries);
        assert_eq!(ids(&entries)[0], "a", "Spotify's order lifts the pin");
        assert_eq!(ids(&rows(&app)), ["a", "b", "c", "d"]);
        app.backend.shutdown();
    }

    /// Duplicate saved keys keep their first rank, while rows absent from
    /// the saved order keep their relative positions without changing source data.
    #[test]
    fn ranked_sorts_keep_first_duplicate_and_stable_order_for_missing_entries() {
        use crate::player::RootlistEntry;

        let mut app = app("ranked-sorts");
        app.settings.liked_songs_pinned = false;
        app.settings.pinned_contexts.clear();
        app.recent_contexts = ["c", "a", "c"].map(uri).to_vec();
        app.settings.sidebar_order = ["c", "a", "c"].map(uri).to_vec();
        app.rootlist = ["c", "a", "c"]
            .map(|id| RootlistEntry::Playlist(uri(id)))
            .to_vec();

        for (sort, expected) in [
            (LibrarySort::RecentlyPlayed, ["c", "a", "b", "d"]),
            (LibrarySort::Spotify, ["c", "a", "b", "d"]),
        ] {
            let mut entries = rows(&app);
            order_entries(&app, Filter::Playlists, sort, &mut entries);
            assert_eq!(ids(&entries), expected, "{sort:?}");
        }

        app.settings.pinned_contexts = ["c", "a", "c"].map(uri).to_vec();
        app.settings.sidebar_order.clear();
        let mut entries = rows(&app);
        order_entries(&app, Filter::Playlists, LibrarySort::Spotify, &mut entries);
        assert_eq!(ids(&entries), ["c", "a", "b", "d"]);
        assert_eq!(ids(&rows(&app)), ["a", "b", "c", "d"]);
        app.backend.shutdown();
    }

    #[test]
    fn spotify_order_keeps_nested_folders_and_pins_visible_when_collapsed() {
        use crate::player::RootlistEntry::{FolderEnd, FolderStart, Playlist};
        let mut app = app("folders");
        app.rootlist = vec![
            FolderStart {
                id: "outer".into(),
                name: "Outer".into(),
            },
            Playlist(uri("a")),
            FolderStart {
                id: "inner".into(),
                name: "Inner".into(),
            },
            Playlist(uri("b")),
            Playlist(uri("c")),
            FolderEnd,
            FolderEnd,
            Playlist(uri("d")),
            Playlist(uri("b")),
        ];
        app.collapsed_folders = vec!["inner".into()];
        app.settings.pinned_contexts = vec![uri("b")];
        let mut entries = vec![];
        folder_rows(&app, "", &mut entries);
        order_entries(&app, Filter::Playlists, LibrarySort::Spotify, &mut entries);
        assert_eq!(
            entries
                .iter()
                .map(|row| (row.name.as_str(), row.depth))
                .collect::<Vec<_>>(),
            [
                ("Alpha", 0),
                ("Outer", 0),
                ("Zebra", 1),
                ("Inner", 1),
                ("Beta", 0)
            ]
        );
        app.collapsed_folders.clear();
        let mut entries = vec![];
        folder_rows(&app, "", &mut entries);
        order_entries(&app, Filter::Playlists, LibrarySort::Spotify, &mut entries);
        assert_eq!(
            entries
                .iter()
                .map(|row| (row.name.as_str(), row.depth))
                .collect::<Vec<_>>(),
            [
                ("Alpha", 0),
                ("Outer", 0),
                ("Zebra", 1),
                ("Inner", 1),
                ("alpha", 2),
                ("Beta", 0)
            ]
        );
        app.backend.shutdown();
    }

    /// Name keeps playlists in their folders, as Spotify does: each folder's
    /// rows follow it in name order, folders sort among their siblings by
    /// name (#651), and a pin stays in its folder: Name lifts no pins.
    #[test]
    fn name_order_sorts_within_each_folder() {
        use crate::player::RootlistEntry::{FolderEnd, FolderStart, Playlist};
        let mut app = app("name-folders");
        app.settings.liked_songs_pinned = false;
        app.settings.pinned_contexts.clear();
        app.settings
            .library_sort
            .insert(Filter::Playlists, LibrarySort::Name);
        app.rootlist = vec![
            FolderStart {
                id: "outer".into(),
                name: "Outer".into(),
            },
            Playlist(uri("a")),
            FolderStart {
                id: "inner".into(),
                name: "Inner".into(),
            },
            Playlist(uri("c")),
            Playlist(uri("b")),
            FolderEnd,
            FolderEnd,
            Playlist(uri("d")),
        ];
        let rows = |app: &App| {
            projected(app, "")
                .iter()
                .map(|row| (row.name.clone(), row.depth))
                .collect::<Vec<_>>()
        };
        let expected = |rows: &[(&str, u8)]| {
            rows.iter()
                .map(|(name, depth)| (name.to_string(), *depth))
                .collect::<Vec<_>>()
        };
        assert_eq!(
            rows(&app),
            expected(&[
                ("Beta", 0),
                ("Liked Songs", 0),
                ("Outer", 0),
                ("Inner", 1),
                ("Alpha", 2),
                ("alpha", 2),
                ("Zebra", 1),
            ])
        );
        let unpinned = rows(&app);
        app.settings.pinned_contexts = vec![uri("b")];
        assert_eq!(rows(&app), unpinned);
        // A search still lists matching playlists flat.
        assert!(projected(&app, "a").iter().all(|row| row.depth == 0));
        app.backend.shutdown();
    }

    #[test]
    fn permute_places_each_entry_at_its_rank() {
        let mut items = ['a', 'b', 'c', 'd', 'e'];
        permute(&mut items, &[3, 0, 4, 1, 2]);
        assert_eq!(items, ['d', 'a', 'e', 'b', 'c']);
    }

    /// A drop before a rolled-up folder lands before the folder, and a
    /// drag from Spotify's order without its session arranges the custom
    /// order.
    #[test]
    fn dragging_before_a_collapsed_folder_keeps_the_drop_position() {
        use crate::player::RootlistEntry::{FolderEnd, FolderStart, Playlist};
        let mut app = app("folder-drop");
        app.rootlist = vec![
            FolderStart {
                id: "folder".into(),
                name: "Folder".into(),
            },
            Playlist(uri("b")),
            Playlist(uri("c")),
            FolderEnd,
            Playlist(uri("d")),
            Playlist(uri("a")),
        ];
        app.collapsed_folders = vec!["folder".into()];
        let mut entries = vec![];
        folder_rows(&app, "", &mut entries);
        order_entries(&app, Filter::Playlists, LibrarySort::Spotify, &mut entries);
        drop_playlist_row(&mut app, &entries, 0, 0, &uri("a"));
        apply_actions(&mut app);
        let tree = app.library_tree().unwrap().rows.clone();
        let start = tree
            .iter()
            .position(|row| matches!(row, FolderStart { id, .. } if id == "folder"))
            .unwrap();
        assert_eq!(tree[start - 1], Playlist(uri("a")), "{tree:?}");
        app.backend.shutdown();
    }

    fn tree_rows(app: &App) -> Vec<Entry> {
        let mut entries = vec![];
        folder_rows(app, "", &mut entries);
        order_entries(app, Filter::Playlists, LibrarySort::Spotify, &mut entries);
        entries
    }

    /// With the session's tree shown in Spotify's order, a drag moves the
    /// row on Spotify: into the folder of the row it lands before, or a
    /// whole folder to the end. Nothing turns into a local order.
    #[test]
    fn dragging_in_spotifys_tree_moves_rows_on_spotify() {
        use crate::folders::{FolderEdit, start_marker};
        use crate::player::RootlistEntry::{FolderEnd, FolderStart, Playlist};
        // #given Spotify's order with a folder holding b and c
        let mut app = app("folder-tree-drop");
        app.settings.sidebar_order.clear();
        app.settings
            .library_sort
            .insert(Filter::Playlists, LibrarySort::Spotify);
        // Demo data stands in for the library; the tree arrives as the
        // session's read would, so the app must take events.
        app.offline = false;
        app.receive_rootlist(vec![
            FolderStart {
                id: "folder".into(),
                name: "Folder".into(),
            },
            Playlist(uri("b")),
            Playlist(uri("c")),
            FolderEnd,
            Playlist(uri("d")),
            Playlist(uri("a")),
        ]);
        app.backend.take_folder_edit_requests();
        assert!(shows_spotify_tree(&app));

        // #when a is dropped in the gap above c
        let entries = tree_rows(&app);
        drop_playlist_row(&mut app, &entries, 0, 2, &uri("a"));
        apply_actions(&mut app);

        // #then it moves into the folder, on Spotify and on screen
        assert_eq!(
            app.backend.take_folder_edit_requests(),
            [FolderEdit::MovePlaylist {
                uri: uri("a"),
                place: Place::Before(Row::Playlist(uri("c"))),
            }]
        );
        assert_eq!(
            crate::folders::parent(&app.rootlist, &Row::Playlist(uri("a"))),
            Some("folder".into())
        );
        assert!(app.settings.sidebar_order.is_empty());
        assert_eq!(selected_sort(&app, Filter::Playlists), LibrarySort::Spotify);

        // #when the folder is dropped below the last row, it moves whole
        let entries = tree_rows(&app);
        drop_playlist_row(
            &mut app,
            &entries,
            0,
            entries.len(),
            &start_marker("folder", None),
        );
        apply_actions(&mut app);
        assert_eq!(
            app.backend.take_folder_edit_requests(),
            [FolderEdit::MoveFolder {
                id: "folder".into(),
                place: Place::End,
            }]
        );
        assert_eq!(app.rootlist.first(), Some(&Playlist(uri("d"))));
        assert_eq!(app.rootlist.last(), Some(&FolderEnd));

        // #when the folder is dropped among its own rows, it stays put
        let before = app.rootlist.clone();
        let entries = tree_rows(&app);
        let inside = entries
            .iter()
            .position(|entry| entry.uri == uri("a"))
            .unwrap();
        let toasts = app.toasts.len();
        drop_playlist_row(&mut app, &entries, 0, inside, &start_marker("folder", None));
        apply_actions(&mut app);
        assert!(app.backend.take_folder_edit_requests().is_empty());
        assert_eq!(app.rootlist, before);
        assert_eq!(app.toasts.len(), toasts, "staying put is not an error");
        app.backend.shutdown();
    }

    /// Before the session has read the tree, a drag in Spotify's order
    /// arranges Sirensong custom order instead, on this computer.
    #[test]
    fn without_the_sessions_tree_a_drag_arranges_the_custom_order() {
        let mut app = app("folder-tree-cached");
        app.settings.sidebar_order.clear();
        app.settings
            .library_sort
            .insert(Filter::Playlists, LibrarySort::Spotify);
        app.rootlist = vec![
            RootlistEntry::Playlist(uri("b")),
            RootlistEntry::Playlist(uri("a")),
        ];
        assert!(!shows_spotify_tree(&app));
        let entries = tree_rows(&app);
        drop_playlist_row(&mut app, &entries, 0, 0, &uri("a"));
        apply_actions(&mut app);
        assert!(app.backend.take_folder_edit_requests().is_empty());
        assert_eq!(selected_sort(&app, Filter::Playlists), LibrarySort::Local);
        let keys = tree_keys(&app);
        let at = |key: &str| keys.iter().position(|held| held == key).unwrap();
        assert_eq!(at(&uri("a")) + 1, at(&uri("b")), "{keys:?}");
        app.backend.shutdown();
    }

    /// Name each row by its folder id or its playlist id, with its depth.
    fn tree_shape(entries: &[Entry]) -> Vec<(String, u8)> {
        entries
            .iter()
            .map(|entry| match &entry.folder {
                Some((id, _, _)) => (id.clone(), entry.depth),
                None => (
                    entry.uri.rsplit(':').next().unwrap().to_string(),
                    entry.depth,
                ),
            })
            .collect()
    }

    /// A folder opens to what it holds, from its own rows down, however it
    /// is rolled up in the tree; Liked Songs and the rest of the library stay
    /// outside. Its subtitle counts what it holds itself, as Spotify does.
    #[test]
    fn an_opened_folder_shows_only_what_it_holds() {
        use crate::player::RootlistEntry::{FolderEnd, FolderStart, Playlist};
        let mut app = app("opened-folder");
        app.settings.sidebar_order.clear();
        app.settings.pinned_contexts.clear();
        app.settings.liked_songs_pinned = false;
        app.settings
            .library_sort
            .insert(Filter::Playlists, LibrarySort::Spotify);
        let folder = |id: &str| FolderStart {
            id: id.into(),
            name: id.into(),
        };
        // d is newly followed: the tree has not met it yet.
        app.rootlist = vec![
            Playlist(uri("a")),
            folder("outer"),
            Playlist(uri("b")),
            folder("inner"),
            Playlist(uri("c")),
            FolderEnd,
            FolderEnd,
            folder("shelf"),
            folder("x"),
            FolderEnd,
            folder("y"),
            FolderEnd,
            FolderEnd,
        ];

        // #then a folder counts its own playlists and its own folders
        let top = projected(&app, "");
        let row = |id: &str| {
            top.iter()
                .find(|entry| entry.folder.as_ref().is_some_and(|(held, _, _)| held == id))
                .unwrap()
        };
        assert_eq!(
            row("outer").subtitle,
            "Folder \u{2022} 1 playlist, 1 folder"
        );
        assert_eq!(row("outer").grid_subtitle, "1 playlist, 1 folder");
        assert_eq!(row("inner").subtitle, "Folder \u{2022} 1 playlist");
        assert_eq!(row("inner").grid_subtitle, "1 playlist");
        assert_eq!(row("shelf").subtitle, "Folder \u{2022} 2 folders");
        assert_eq!(row("shelf").grid_subtitle, "2 folders");
        assert_eq!(row("x").subtitle, "Folder \u{2022} 0 playlists");
        assert_eq!(ids(&top).last(), Some(&"d"), "d waits at the end");

        // #when the folder, rolled up in the tree, is opened
        app.collapsed_folders = vec!["outer".into()];
        app.actions
            .push(Action::EnterLibraryFolder(Some("outer".into())));
        apply_actions(&mut app);

        // #then only what it holds is listed, from its own depth; d, in no
        // folder, stays outside
        assert_eq!(
            tree_shape(&projected(&app, "")),
            [("b".into(), 0), ("inner".into(), 0), ("c".into(), 1)]
        );

        // #then a flat sort lists everything inside it, nested rows too
        app.settings
            .library_sort
            .insert(Filter::Playlists, LibrarySort::RecentlyPlayed);
        let flat = projected(&app, "");
        let mut flat = ids(&flat);
        flat.sort_unstable();
        assert_eq!(flat, ["b", "c"]);
        // Every fixture name holds an "a"; only the folder's are found.
        let found = projected(&app, "a");
        let mut found = ids(&found);
        found.sort_unstable();
        assert_eq!(found, ["b", "c"], "a search stays in the folder");

        // #then a folder that is gone opens nothing: the library is back
        app.settings
            .library_sort
            .insert(Filter::Playlists, LibrarySort::Spotify);
        app.rootlist
            .retain(|row| !matches!(row, FolderStart { id, .. } if id == "outer"));
        app.rootlist.remove(
            app.rootlist
                .iter()
                .rposition(|row| *row == FolderEnd)
                .unwrap(),
        );
        let back = projected(&app, "");
        assert!(back[0].liked);
        assert_eq!(back.len(), 9);

        // #then the way back leads up to the whole library
        app.actions.push(Action::EnterLibraryFolder(None));
        apply_actions(&mut app);
        assert_eq!(app.library_folder, None);
        app.backend.shutdown();
    }

    /// Dropped below the last row of an opened folder, a playlist stays in
    /// that folder: after its last playlist, or just before a last folder,
    /// as near as Spotify's anchors reach.
    #[test]
    fn a_drop_below_an_opened_folder_stays_in_it() {
        use crate::folders::FolderEdit;
        use crate::player::RootlistEntry::{FolderEnd, FolderStart, Playlist};
        let mut app = app("opened-folder-drop");
        app.settings.sidebar_order.clear();
        app.settings.pinned_contexts.clear();
        app.settings.liked_songs_pinned = false;
        app.settings
            .library_sort
            .insert(Filter::Playlists, LibrarySort::Spotify);
        app.offline = false;
        let folder = |id: &str| FolderStart {
            id: id.into(),
            name: id.into(),
        };
        app.receive_rootlist(vec![
            folder("outer"),
            folder("inner"),
            Playlist(uri("c")),
            FolderEnd,
            Playlist(uri("b")),
            FolderEnd,
            Playlist(uri("d")),
            Playlist(uri("a")),
        ]);
        app.backend.take_folder_edit_requests();
        app.library_folder = Some("outer".into());

        // #when c leaves its folder for the bottom of the opened one
        let entries = projected(&app, "");
        assert_eq!(
            tree_shape(&entries),
            [("inner".into(), 0), ("c".into(), 1), ("b".into(), 0)]
        );
        drop_playlist_row(&mut app, &entries, 0, entries.len(), &uri("c"));
        apply_actions(&mut app);

        // #then it lands after b, still in the opened folder
        assert_eq!(
            app.backend.take_folder_edit_requests(),
            [FolderEdit::MovePlaylist {
                uri: uri("c"),
                place: Place::AfterPlaylist(uri("b")),
            }]
        );
        assert_eq!(
            crate::folders::parent(&app.rootlist, &Row::Playlist(uri("c"))),
            Some("outer".into())
        );

        // #when the opened folder ends in a folder, a drop below lands
        // just before that folder
        app.library_folder = Some("outer".into());
        app.rootlist = vec![
            folder("outer"),
            Playlist(uri("b")),
            Playlist(uri("c")),
            folder("inner"),
            FolderEnd,
            FolderEnd,
            Playlist(uri("d")),
            Playlist(uri("a")),
        ];
        let entries = projected(&app, "");
        drop_playlist_row(&mut app, &entries, 0, entries.len(), &uri("b"));
        apply_actions(&mut app);
        assert_eq!(
            app.backend.take_folder_edit_requests(),
            [FolderEdit::MovePlaylist {
                uri: uri("b"),
                place: Place::Before(Row::Folder("inner".into())),
            }]
        );
        assert_eq!(
            crate::folders::parent(&app.rootlist, &Row::Playlist(uri("b"))),
            Some("outer".into())
        );
        app.backend.shutdown();
    }

    /// Back leads to the folder around the opened one, then to the top.
    /// The + button's folder goes inside the opened one, an empty opened
    /// folder takes a drop first inside it, and below a folder that ends in
    /// a folder the drop line shows above that folder, where a row lands.
    /// A folder that goes away closes.
    #[test]
    fn an_opened_folder_knows_its_way_back_and_where_rows_go() {
        use crate::player::RootlistEntry::{FolderEnd, FolderStart, Playlist};
        let mut app = app("opened-folder-ways");
        app.settings.sidebar_order.clear();
        app.settings.pinned_contexts.clear();
        app.settings.liked_songs_pinned = false;
        app.settings
            .library_sort
            .insert(Filter::Playlists, LibrarySort::Spotify);
        app.offline = false;
        let folder = |id: &str| FolderStart {
            id: id.into(),
            name: id.into(),
        };
        app.receive_rootlist(vec![
            folder("outer"),
            Playlist(uri("b")),
            folder("inner"),
            FolderEnd,
            FolderEnd,
            Playlist(uri("d")),
            Playlist(uri("a")),
        ]);
        app.backend.take_folder_edit_requests();
        assert_eq!(way_back(&app, "inner"), Some("outer".into()));
        assert_eq!(way_back(&app, "outer"), None);
        assert_eq!(new_folder_place(&app, Filter::Playlists), Place::Start);

        app.library_folder = Some("inner".into());
        assert_eq!(
            new_folder_place(&app, Filter::Playlists),
            Place::InFolder("inner".into())
        );
        assert_eq!(new_folder_place(&app, Filter::Albums), Place::Start);
        assert_eq!(end_place(&app), Place::InFolder("inner".into()));

        app.library_folder = Some("outer".into());
        let entries = projected(&app, "");
        assert_eq!(tree_shape(&entries), [("b".into(), 0), ("inner".into(), 0)]);
        assert_eq!(landing_slot(&app, &entries, entries.len()), 1);
        assert_eq!(landing_slot(&app, &entries, 0), 0);
        app.library_folder = None;
        let entries = projected(&app, "");
        assert_eq!(landing_slot(&app, &entries, entries.len()), entries.len());

        app.library_folder = Some("inner".into());
        app.receive_rootlist(vec![
            folder("outer"),
            Playlist(uri("b")),
            FolderEnd,
            Playlist(uri("d")),
            Playlist(uri("a")),
        ]);
        assert_eq!(app.library_folder, None);
        app.backend.shutdown();
    }

    /// The kinds are checkboxes: Playlists alone to begin with, each click
    /// ticks or unticks one, and none ticked lists every kind.
    #[test]
    fn library_kinds_tick_like_checkboxes() {
        let shown = Shown::default();
        assert_eq!(shown.shelves(), [Filter::Playlists]);
        let both = shown.toggled(Filter::Albums);
        assert_eq!(both.shelves(), [Filter::Playlists, Filter::Albums]);
        let albums = both.toggled(Filter::Playlists);
        assert_eq!(albums.shelves(), [Filter::Albums]);
        assert_eq!(albums.toggled(Filter::Albums).shelves(), SHELVES);
        assert!(Shown::only(Filter::Podcasts).has(Filter::Podcasts));
        assert!(!Shown::only(Filter::Podcasts).has(Filter::Artists));
    }

    /// Several kinds share one order, chosen among those they all take,
    /// and kept together a kind at a time, a thin line between kinds; or
    /// mixed in one flat list. A folder opened into lists only itself.
    #[test]
    fn several_kinds_list_grouped_or_mixed_in_one_order() {
        use crate::player::RootlistEntry::{FolderEnd, FolderStart, Playlist};
        let mut app = app("mixed-kinds");
        app.settings.pinned_contexts.clear();
        app.settings.liked_songs_pinned = false;
        let shelves = [Filter::Playlists, Filter::Albums];
        assert_eq!(
            mixed_sorts(&shelves),
            [
                LibrarySort::RecentlyPlayed,
                LibrarySort::Name,
                LibrarySort::Local
            ]
        );
        assert!(
            mixed_sorts(&[Filter::Albums, Filter::Podcasts]).contains(&LibrarySort::RecentlyAdded)
        );
        app.settings.library_mixed_sort = Some(LibrarySort::RecentlyAdded);
        assert_eq!(
            mixed_sort(&app, &shelves),
            LibrarySort::RecentlyPlayed,
            "playlists have no dates"
        );
        app.settings.library_mixed_sort = Some(LibrarySort::Name);
        assert_eq!(mixed_sort(&app, &shelves), LibrarySort::Name);
        // A sort chosen for playlists alone stays theirs.
        app.settings
            .library_sort
            .insert(Filter::Playlists, LibrarySort::RecentlyPlayed);
        app.rootlist = vec![
            FolderStart {
                id: "f".into(),
                name: "Folder".into(),
            },
            Playlist(uri("a")),
            FolderEnd,
            Playlist(uri("b")),
            Playlist(uri("c")),
            Playlist(uri("d")),
        ];

        // #then grouped: the playlists in name order, folder and all, then
        // the albums in name order, from the line between them
        app.settings.library_group_kinds = true;
        let grouped = library_rows(&app, &shelves, "");
        let start = &grouped.group_starts[..];
        let &[albums_from] = start else {
            panic!("{start:?}")
        };
        assert!(
            grouped.entries[..albums_from]
                .iter()
                .all(|entry| entry.folder.is_some()
                    || entry.liked
                    || entry.uri.starts_with("spotify:playlist:"))
        );
        assert!(
            grouped.entries[..albums_from]
                .iter()
                .any(|entry| entry.folder.is_some())
        );
        assert!(
            grouped.entries[albums_from..]
                .iter()
                .all(|entry| entry.uri.starts_with("spotify:album:"))
        );
        let names = |entries: &[Entry]| -> Vec<String> {
            entries
                .iter()
                .map(|entry| entry.name.to_lowercase())
                .collect()
        };
        let mut sorted = names(&grouped.entries[albums_from..]);
        sorted.sort();
        assert_eq!(names(&grouped.entries[albums_from..]), sorted);

        // #then mixed: one flat list in name order, no folders, no lines
        app.settings.library_group_kinds = false;
        let mixed = library_rows(&app, &shelves, "");
        assert!(mixed.group_starts.is_empty());
        assert!(
            mixed
                .entries
                .iter()
                .all(|entry| entry.folder.is_none() && entry.depth == 0)
        );
        assert!(
            mixed
                .entries
                .iter()
                .any(|entry| entry.uri.starts_with("spotify:album:"))
        );
        let mut sorted = names(&mixed.entries);
        sorted.sort();
        assert_eq!(names(&mixed.entries), sorted);
        assert_eq!(
            mixed.entries.len(),
            grouped.entries.len() - 1,
            "all but the folder row"
        );

        // #then one kind keeps its own order
        let alone = library_rows(&app, &[Filter::Playlists], "");
        assert!(alone.group_starts.is_empty());

        // #then a folder opened into lists only itself, whatever is ticked
        let shown = Shown::default().toggled(Filter::Albums);
        assert_eq!(listed_shelves(&app, shown), shelves);
        app.library_folder = Some("f".into());
        assert_eq!(listed_shelves(&app, shown), [Filter::Playlists]);
        assert_eq!(
            listed_shelves(&app, Shown::only(Filter::Albums)),
            [Filter::Albums]
        );
        app.backend.shutdown();
    }

    /// Local Files joins the Library once there is a folder or song to
    /// play from, right after Liked Songs in Spotify's order; it can be
    /// searched for, and stays out of an opened folder.
    #[test]
    fn local_files_join_the_library_after_liked_songs() {
        use crate::player::RootlistEntry::{FolderEnd, FolderStart, Playlist};
        let mut app = app("local-files-row");
        app.settings.pinned_contexts.clear();
        app.settings.liked_songs_pinned = false;
        app.settings
            .library_sort
            .insert(Filter::Playlists, LibrarySort::Spotify);
        let local = |rows: &[Entry]| rows.iter().position(|entry| entry.page == Page::LocalFiles);
        assert_eq!(local(&projected(&app, "")), None, "nowhere to look yet");
        app.settings
            .set_local_files_folders(&[std::path::PathBuf::from("/music")]);
        let rows = projected(&app, "");
        assert!(rows[0].liked);
        assert_eq!(local(&rows), Some(1));
        assert!(rows[1].uri.is_empty(), "never sent to Spotify");
        assert!(local(&projected(&app, "local")).is_some());
        assert_eq!(local(&projected(&app, "zebra")), None);
        app.rootlist = vec![
            FolderStart {
                id: "f".into(),
                name: "f".into(),
            },
            Playlist(uri("a")),
            FolderEnd,
        ];
        app.library_folder = Some("f".into());
        assert_eq!(local(&projected(&app, "")), None);
        app.backend.shutdown();
    }

    /// In the grid, each kind starts a fresh row.
    #[test]
    fn grid_kinds_start_fresh_rows() {
        assert_eq!(grid_rows(5, 2, &[]), [(0, 2), (2, 4), (4, 5)]);
        assert_eq!(grid_rows(5, 2, &[3]), [(0, 2), (2, 3), (3, 5)]);
        assert_eq!(grid_rows(4, 3, &[1, 2]), [(0, 1), (1, 2), (2, 4)]);
        assert_eq!(grid_rows(0, 3, &[]), []);
        assert_eq!(
            grid_rows(3, 3, &[0, 3, 9]),
            [(0, 3)],
            "out-of-range starts are ignored"
        );
    }

    /// A pinned folder rises to the top with what it holds, open or rolled
    /// up as it was, and the pin block counts its rows; a folder dropped
    /// among the pins is pinned on Spotify.
    #[test]
    fn a_pinned_folder_rises_with_what_it_holds() {
        use crate::player::RootlistEntry::{FolderEnd, FolderStart, Playlist};
        let mut app = app("pinned-folder");
        app.offline = false;
        app.settings.sidebar_order.clear();
        app.settings.pinned_contexts.clear();
        app.settings.liked_songs_pinned = false;
        app.settings
            .library_sort
            .insert(Filter::Playlists, LibrarySort::Spotify);
        let folder = |id: &str| FolderStart {
            id: id.into(),
            name: id.into(),
        };
        app.receive_rootlist(vec![
            Playlist(uri("a")),
            folder("f1"),
            Playlist(uri("b")),
            folder("f2"),
            Playlist(uri("c")),
            FolderEnd,
            FolderEnd,
            folder("f3"),
            FolderEnd,
            Playlist(uri("d")),
        ]);
        let user = app.user_id().unwrap().to_string();
        app.spotify_pins = Some(vec![crate::pins::folder_uri(&user, "f1")]);
        app.backend.take_pin_requests();

        let entries = projected(&app, "");
        let shape: Vec<(&str, u8)> = entries
            .iter()
            .map(|entry| match &entry.folder {
                Some((id, _, _)) => (id.as_str(), entry.depth),
                None => (entry.uri.rsplit(':').next().unwrap(), entry.depth),
            })
            .collect();
        assert_eq!(
            shape,
            [
                ("f1", 0),
                ("b", 1),
                ("f2", 1),
                ("c", 2),
                ("", 0),
                ("a", 0),
                ("f3", 0),
                ("d", 0)
            ]
        );
        assert_eq!(pinned_rows(&entries, &app.library_pins()), 4);

        app.collapsed_folders = vec!["f1".into()];
        let entries = projected(&app, "");
        assert_eq!(pinned_rows(&entries, &app.library_pins()), 1);

        // f3 dropped into the pin block is pinned, by its library URI.
        drop_playlist_row(
            &mut app,
            &entries,
            1,
            0,
            &crate::folders::start_marker("f3", None),
        );
        apply_actions(&mut app);
        assert_eq!(
            app.backend.take_pin_requests(),
            [(crate::pins::folder_uri(&user, "f3"), true)]
        );
        app.backend.shutdown();
    }

    /// Ranking keeps everything unpinned in its order. Unstable sorts keep
    /// small lists in order by chance; a library is large.
    #[test]
    fn ranking_keeps_a_large_library_in_its_order() {
        let mut items: Vec<usize> = (0..500).collect();
        let mut ranks = vec![usize::MAX; 500];
        ranks[321] = 0;
        ranks[7] = 1;
        sort_by_ranks(&mut items, &ranks);
        let mut expected = vec![321, 7];
        expected.extend((0..500).filter(|item| *item != 321 && *item != 7));
        assert_eq!(items, expected);
    }

    #[test]
    fn a_menu_never_offers_a_folder_itself_or_where_it_already_is() {
        use crate::player::RootlistEntry::{FolderEnd, FolderStart, Playlist};
        let folder = |id: &str| FolderStart {
            id: id.into(),
            name: id.into(),
        };
        let rows = vec![
            folder("outer"),
            folder("inner"),
            Playlist(uri("a")),
            FolderEnd,
            FolderEnd,
            folder("other"),
            FolderEnd,
            Playlist(uri("b")),
        ];
        let ids = |targets: &[crate::folders::Folder]| {
            targets
                .iter()
                .map(|folder| folder.id.clone())
                .collect::<Vec<_>>()
        };
        // A playlist in "inner" can leave it, or go anywhere else.
        let (out, targets) = folder_targets(&rows, &Row::Playlist(uri("a"))).unwrap();
        assert_eq!(out, Some(Place::Before(Row::Folder("inner".into()))));
        assert_eq!(ids(&targets), ["outer", "other"]);
        // A top-level playlist has nothing to leave.
        let (out, targets) = folder_targets(&rows, &Row::Playlist(uri("b"))).unwrap();
        assert_eq!(out, None);
        assert_eq!(ids(&targets), ["outer", "inner", "other"]);
        // "outer" can go only into "other": not itself, not "inner".
        let (out, targets) = folder_targets(&rows, &Row::Folder("outer".into())).unwrap();
        assert_eq!(out, None);
        assert_eq!(ids(&targets), ["other"]);
        // "inner" can leave "outer", or go into "other".
        let (out, targets) = folder_targets(&rows, &Row::Folder("inner".into())).unwrap();
        assert_eq!(out, Some(Place::Before(Row::Folder("outer".into()))));
        assert_eq!(ids(&targets), ["other"]);
        assert!(folder_targets(&rows, &Row::Playlist(uri("gone"))).is_none());
    }

    #[test]
    fn folder_names_and_subtitles_follow_the_locale() {
        use crate::i18n::Locale;
        use crate::player::RootlistEntry::{FolderEnd, FolderStart, Playlist};
        let mut app = app("folder-locale");
        app.locale = Locale::German;
        app.rootlist = vec![
            FolderStart {
                id: "folder".into(),
                name: String::new(),
            },
            Playlist(uri("a")),
            Playlist(uri("b")),
            FolderEnd,
        ];
        let mut entries = vec![];
        folder_rows(&app, "", &mut entries);
        assert_eq!(entries[0].name, "Ordner");
        assert_eq!(entries[0].subtitle, "Ordner • 2 Playlists");
        assert_eq!(entries[0].grid_subtitle, "2 Playlists");
        app.backend.shutdown();
    }

    #[test]
    fn added_sort_uses_actual_instants_and_keeps_missing_dates_last() {
        let mut app = app("dates");
        let mut entries = rows(&app);
        for (row, value) in entries.iter_mut().zip([
            Some("2026-09-09T09:00:00Z"),
            Some("2026-09-09T10:00:00+02:00"),
            None,
            Some("unknown"),
        ]) {
            row.added_at = saved_time(value);
        }
        entries.swap(0, 1);
        order_entries(
            &app,
            Filter::Albums,
            LibrarySort::RecentlyAdded,
            &mut entries,
        );
        assert_eq!(ids(&entries), ["a", "b", "c", "d"]);
        assert!(!LibrarySort::RecentlyAdded.supports(Filter::Playlists));
        assert!(!LibrarySort::RecentlyAdded.supports(Filter::Artists));
        assert!(LibrarySort::RecentlyAdded.supports(Filter::Podcasts));
        app.backend.shutdown();
    }

    /// On a phone Home's map behind the Library tab leaves the Library its
    /// Search button; on a desktop that map sits beside it and searches
    /// for it.
    #[test]
    fn a_phone_keeps_the_library_search_behind_home_s_map() {
        let mut app = app("phone-search");
        app.settings.home.map_search = true;
        app.settings.home.playlist_map = true;
        app.settings.sidebar_map = false;
        assert!(app.home_map_shown(), "Home shows its map");
        app.phone = false;
        assert!(!library_keeps_its_search(&app), "the map beside it searches");
        app.phone = true;
        assert!(library_keeps_its_search(&app), "the phone keeps its button");
        app.settings.home.playlist_map = false;
        app.phone = false;
        assert!(library_keeps_its_search(&app), "no map, its own search");
        app.backend.shutdown();
    }

    /// A search rings what it finds on the map and leaves the rest listed;
    /// with marking off it is a filter again.
    #[test]
    fn a_search_marks_what_it_finds_on_the_map() {
        let mut app = app("map-search");
        assert!(app.settings.home.map_highlight && app.settings.home.map_search);
        let all = map_rows(&app);
        let target = all
            .iter()
            .find(|row| row.page.is_some() && row.entry.as_ref().is_some_and(|entry| !entry.liked))
            .unwrap();
        let (key, name) = (target.key.clone(), target.name.clone());
        app.library.filter = name.clone();
        let rows = map_rows(&app);
        let found = rows.iter().find(|row| row.key == key).unwrap();
        assert!(found.matched, "{name} is marked");
        let listed = |rows: &[MapRow]| rows.iter().map(|row| row.listed).collect::<Vec<_>>();
        assert_eq!(listed(&rows), listed(&all), "nothing is left out");
        assert!(
            rows.iter()
                .filter(|row| row.matched)
                .all(|row| row.page.is_some())
        );
        app.settings.home.map_highlight = false;
        let rows = map_rows(&app);
        assert_ne!(listed(&rows), listed(&all), "a filter again");
        app.backend.shutdown();
    }

    /// A row dropped on the middle of a folder goes inside it, in the tree
    /// the Library shows, where that tree can take it.
    #[test]
    fn a_row_dropped_on_a_folder_goes_inside() {
        use crate::player::RootlistEntry::{FolderEnd, FolderStart, Playlist};
        let mut app = app("folder-drop");
        app.rootlist = vec![
            FolderStart {
                id: "f".into(),
                name: "Folder".into(),
            },
            Playlist(uri("b")),
            FolderEnd,
            Playlist(uri("a")),
        ];
        app.collapsed_folders.clear();
        app.settings.library_kinds = vec![Filter::Playlists];
        let ctx = egui::Context::default();
        egui::DragAndDrop::set_payload(
            &ctx,
            DragEntry {
                uri: uri("a"),
                title: "a".into(),
                image: None,
            },
        );
        // Spotify's tree, not yet changeable here: nowhere to go.
        let entries = library_rows(&app, &[Filter::Playlists], "").entries;
        let folder = entries
            .iter()
            .position(|entry| entry.folder.is_some())
            .unwrap();
        assert!(folder_drop(&app, &ctx, &entries, folder).is_none());
        assert!(
            folder_drop(&app, &ctx, &entries, folder + 1).is_none(),
            "not a folder"
        );
        app.settings
            .library_sort
            .insert(Filter::Playlists, LibrarySort::Local);
        app.keep_library_tree(false);
        let entries = library_rows(&app, &[Filter::Playlists], "").entries;
        let folder = entries
            .iter()
            .position(|entry| entry.folder.is_some())
            .unwrap();
        let (at, action) = folder_drop(&app, &ctx, &entries, folder).unwrap();
        assert_eq!(at, folder);
        assert!(matches!(
            action,
            Action::EditLibraryTree(FolderEdit::MovePlaylist { uri: ref moved, place: Place::InFolder(ref id) })
                if *moved == uri("a") && id == "f"
        ));
        app.backend.shutdown();
    }

    /// The map follows Sirensong custom order: its own tree, any kind in
    /// any folder, and a drag on it arranges that tree.
    #[test]
    fn the_map_follows_the_custom_order() {
        use crate::folders::{FolderEdit, Place, Row};
        use crate::player::RootlistEntry::{FolderEnd, FolderStart, Playlist};
        let mut app = app("custom-map");
        app.rootlist = vec![
            FolderStart {
                id: "f".into(),
                name: "Folder".into(),
            },
            Playlist(uri("b")),
            FolderEnd,
            Playlist(uri("a")),
        ];
        app.collapsed_folders.clear();
        app.settings.library_kinds = vec![Filter::Playlists, Filter::Albums];
        app.settings.library_mixed_sort = Some(LibrarySort::Local);
        app.library.albums.loaded_once = true;
        app.library.albums.next_offset = None;
        let album = app.library.albums.items[0].album.uri.clone();
        app.keep_library_tree(false);
        app.actions
            .push(Action::EditLibraryTree(FolderEdit::MovePlaylist {
                uri: album.clone(),
                place: Place::InFolder("f".into()),
            }));
        apply_actions(&mut app);
        let rows = map_rows(&app);
        assert!(
            rows.iter().all(|row| row.group.is_none()),
            "one tree, no kind branches"
        );
        let folder = rows
            .iter()
            .position(|row| row.folder.as_deref() == Some("f"))
            .unwrap();
        let inside: Vec<&str> = rows[folder + 1..]
            .iter()
            .take_while(|row| row.depth > rows[folder].depth)
            .map(|row| row.key.as_str())
            .collect();
        assert!(
            inside.contains(&album.as_str()) && inside.contains(&uri("b").as_str()),
            "{inside:?}"
        );
        let nodes = crate::ui::playlist_map::graph(&app, false);
        let moved = nodes.iter().find(|node| node.key == uri("a")).unwrap();
        let into = nodes.iter().find(|node| node.key == "folder:f").unwrap();
        let landing =
            crate::ui::playlist_map::landing(&app, into, &Row::Playlist(uri("a")), &moved.name)
                .unwrap();
        assert!(matches!(
            tree_action(&app, landing.edit),
            Action::EditLibraryTree(_)
        ));
        // An album can be moved on the map too.
        let album_node = nodes.iter().find(|node| node.key == album).unwrap();
        assert!(
            crate::ui::playlist_map::landing(
                &app,
                moved,
                &Row::Playlist(album.clone()),
                &album_node.name
            )
            .is_some()
        );
        app.backend.shutdown();
    }

    /// The keys Sirensong custom order's tree places, in order.
    fn tree_keys(app: &App) -> Vec<String> {
        app.library_tree()
            .iter()
            .flat_map(|tree| tree.rows.iter())
            .filter_map(|row| match row {
                RootlistEntry::Playlist(key) => Some(key.clone()),
                _ => None,
            })
            .collect()
    }

    /// Sirensong custom order starts from Spotify's tree, Liked Songs and
    /// the pins first, places a kind it sees for the first time at the end,
    /// and holds any kind at any depth: a drag moves an album into a folder,
    /// on this computer only.
    #[test]
    fn the_custom_order_starts_from_spotifys_tree_and_holds_any_kind() {
        use crate::player::RootlistEntry::{FolderEnd, FolderStart, Playlist};
        let mut app = app("custom-tree");
        let spotify = vec![
            FolderStart {
                id: "f".into(),
                name: "Folder".into(),
            },
            Playlist(uri("b")),
            FolderEnd,
            Playlist(uri("a")),
            Playlist(uri("c")),
            Playlist(uri("d")),
        ];
        app.rootlist = spotify.clone();
        app.collapsed_folders.clear();
        app.settings.pinned_contexts = vec![uri("c")];
        app.settings.library_kinds = vec![Filter::Playlists, Filter::Albums];
        app.settings.library_mixed_sort = Some(LibrarySort::Local);
        // Not kept in step with Spotify, pins rise to the top.
        app.settings.library_sync = false;
        app.library.albums.loaded_once = true;
        app.library.albums.next_offset = None;
        let album = app.library.albums.items[0].album.uri.clone();
        assert!(custom_order_shown(&app));
        app.keep_library_tree(false);
        let keys = tree_keys(&app);
        assert_eq!(
            &keys[..3],
            [LIKED_SONGS_KEY.to_string(), uri("c"), uri("b")]
        );
        let first_album = keys.iter().position(|key| *key == album).unwrap();
        assert!(
            keys[..first_album].contains(&uri("d")),
            "a kind seen for the first time goes after what was placed: {keys:?}"
        );

        let rows = library_rows(&app, &[Filter::Playlists, Filter::Albums], "").entries;
        let at = |rows: &[Entry], key: &str| {
            rows.iter()
                .position(|entry| entry.ordering_key() == key)
                .unwrap_or_else(|| panic!("{key} not listed"))
        };
        let folder = rows
            .iter()
            .position(|entry| entry.folder.is_some())
            .unwrap();
        assert_eq!(rows[folder + 1].ordering_key(), uri("b"));
        assert_eq!(rows[folder + 1].depth, 1);
        drop_custom_row(&mut app, &rows, folder + 1, &album);
        apply_actions(&mut app);
        let rows = library_rows(&app, &[Filter::Playlists, Filter::Albums], "").entries;
        assert_eq!(
            at(&rows, &album),
            folder + 1,
            "the album went into the folder"
        );
        assert_eq!(rows[folder + 1].depth, 1);
        assert!(
            app.backend.take_folder_edit_requests().is_empty(),
            "only this computer's tree changed"
        );
        assert_eq!(app.rootlist, spotify);

        // Albums alone: the folder holding one stays, others go.
        app.settings.library_kinds = vec![Filter::Albums];
        app.settings
            .library_sort
            .insert(Filter::Albums, LibrarySort::Local);
        let rows = library_rows(&app, &[Filter::Albums], "").entries;
        assert!(rows.iter().any(|entry| entry.folder.is_some()));
        assert!(
            rows.iter()
                .all(|entry| entry.folder.is_some() || !entry.uri.contains(":playlist:"))
        );
        app.backend.shutdown();
    }

    /// A drag in a sorted view arranges Sirensong custom order, which then
    /// shows, with the row before the one under the gap.
    #[test]
    fn a_drag_in_a_sorted_view_arranges_the_custom_order() {
        let mut app = app("sorted-drag");
        app.settings
            .library_sort
            .insert(Filter::Playlists, LibrarySort::Name);
        let entries = projected(&app, "");
        let slot = entries
            .iter()
            .position(|entry| entry.uri == uri("d"))
            .unwrap();
        drop_playlist_row(&mut app, &entries, 0, slot, &uri("a"));
        apply_actions(&mut app);
        assert_eq!(selected_sort(&app, Filter::Playlists), LibrarySort::Local);
        let keys = tree_keys(&app);
        let at = |key: &str| keys.iter().position(|held| held == key).unwrap();
        assert_eq!(at(&uri("a")) + 1, at(&uri("d")), "{keys:?}");
        app.backend.shutdown();
    }

    /// Folders made, renamed and removed in the custom order change only
    /// this computer's tree; Liked Songs and Local Files move like the rest.
    #[test]
    fn folder_edits_in_the_custom_order_stay_on_this_computer() {
        let mut app = app("custom-folders");
        app.settings
            .library_sort
            .insert(Filter::Playlists, LibrarySort::Local);
        app.keep_library_tree(false);
        let rows = library_rows(&app, &[Filter::Playlists], "").entries;
        assert_eq!(rows[0].ordering_key(), LIKED_SONGS_KEY);
        app.apply(
            Action::EditLibraryTree(FolderEdit::Create {
                id: "mine".into(),
                name: "Mine".into(),
                place: Place::Start,
                adopt: Some(LIKED_SONGS_KEY.into()),
            }),
            &egui::Context::default(),
        );
        app.apply(
            Action::EditLibraryTree(FolderEdit::Rename {
                id: "mine".into(),
                name: "Kept".into(),
            }),
            &egui::Context::default(),
        );
        let rows = library_rows(&app, &[Filter::Playlists], "").entries;
        assert_eq!(rows[0].name, "Kept");
        assert_eq!(rows[1].ordering_key(), LIKED_SONGS_KEY);
        assert_eq!(rows[1].depth, 1);
        assert!(app.backend.take_folder_edit_requests().is_empty());
        app.apply(
            Action::EditLibraryTree(FolderEdit::Remove { id: "mine".into() }),
            &egui::Context::default(),
        );
        let rows = library_rows(&app, &[Filter::Playlists], "").entries;
        assert!(rows.iter().all(|entry| entry.folder.is_none()));
        assert_eq!(
            rows[0].ordering_key(),
            LIKED_SONGS_KEY,
            "the folder's rows stay"
        );
        app.backend.shutdown();
    }

    /// A folder made in the custom order shows at once, even empty; and
    /// a folder opened holds Liked Songs when it was put there.
    #[test]
    fn a_new_folder_shows_empty_and_an_opened_one_holds_liked_songs() {
        let mut app = app("custom-empty-folder");
        app.settings
            .library_sort
            .insert(Filter::Playlists, LibrarySort::Local);
        app.keep_library_tree(true);
        app.apply(
            Action::EditLibraryTree(FolderEdit::Create {
                id: "new".into(),
                name: "New".into(),
                place: Place::Start,
                adopt: None,
            }),
            &egui::Context::default(),
        );
        let rows = library_rows(&app, &[Filter::Playlists], "").entries;
        assert!(
            rows.iter().any(|entry| entry.name == "New"),
            "the empty folder shows"
        );
        app.apply(
            Action::EditLibraryTree(FolderEdit::MovePlaylist {
                uri: LIKED_SONGS_KEY.into(),
                place: Place::InFolder("new".into()),
            }),
            &egui::Context::default(),
        );
        app.apply(
            Action::EnterLibraryFolder(Some("new".into())),
            &egui::Context::default(),
        );
        let rows = library_rows(&app, &[Filter::Playlists], "").entries;
        assert_eq!(
            rows.len(),
            1,
            "{:?}",
            rows.iter().map(|row| &row.name).collect::<Vec<_>>()
        );
        assert!(rows[0].liked);
        app.backend.shutdown();
    }

    /// The first tree waits for Spotify's, and one made flat before
    /// Spotify's folders arrived gives way to them until it is changed.
    #[test]
    fn the_first_tree_waits_for_spotifys_folders() {
        use crate::player::RootlistEntry::{FolderEnd, FolderStart, Playlist};
        let mut app = app("custom-seed-timing");
        app.settings
            .library_sort
            .insert(Filter::Playlists, LibrarySort::Local);
        app.rootlist.clear();
        app.rootlist_live = false;
        app.keep_library_tree(false);
        assert!(app.library_tree().is_none(), "nothing to start from yet");
        app.keep_library_tree(true);
        assert!(app.library_tree().is_some(), "an edit cannot wait");
        app.rootlist = vec![
            FolderStart {
                id: "f".into(),
                name: "Folder".into(),
            },
            Playlist(uri("a")),
            FolderEnd,
        ];
        app.keep_library_tree(false);
        let rows = &app.library_tree().unwrap().rows;
        assert!(
            rows.iter().any(|row| matches!(row, FolderStart { .. })),
            "{rows:?}"
        );
        // Once changed, it is the listener's and stays.
        app.apply(
            Action::EditLibraryTree(FolderEdit::Remove { id: "f".into() }),
            &egui::Context::default(),
        );
        app.keep_library_tree(false);
        assert!(
            !app.library_tree()
                .unwrap()
                .rows
                .iter()
                .any(|row| matches!(row, FolderStart { .. }))
        );
        app.backend.shutdown();
    }

    /// Each account keeps its own custom order.
    #[test]
    fn each_account_keeps_its_own_custom_order() {
        let mut app = app("custom-accounts");
        app.settings
            .library_sort
            .insert(Filter::Playlists, LibrarySort::Local);
        app.keep_library_tree(true);
        app.apply(
            Action::EditLibraryTree(FolderEdit::Create {
                id: "mine".into(),
                name: "Mine".into(),
                place: Place::Start,
                adopt: None,
            }),
            &egui::Context::default(),
        );
        let first = app.library_tree().unwrap().clone();
        app.user.as_mut().unwrap().id = "another-account".into();
        assert!(app.library_tree().is_none());
        app.keep_library_tree(true);
        assert_ne!(app.library_tree().unwrap(), &first);
        app.user.as_mut().unwrap().id = first_account(&app);
        assert_eq!(app.library_tree(), Some(&first));
        app.backend.shutdown();
    }

    fn first_account(app: &App) -> String {
        app.settings
            .library_trees
            .keys()
            .find(|account| *account != "another-account")
            .unwrap()
            .clone()
    }

    #[test]
    fn preferences_and_the_custom_tree_round_trip() {
        let mut app = app("migration");
        app.settings = serde_json::from_str(
            r#"{"sidebar_order":["spotify:playlist:c","spotify:playlist:a","spotify:playlist:b"]}"#,
        )
        .unwrap();
        // A saved local arrangement keeps the custom order chosen.
        assert_eq!(selected_sort(&app, Filter::Playlists), LibrarySort::Local);
        assert_eq!(selected_sort(&app, Filter::Albums), LibrarySort::Library);
        let account = app.user_id().unwrap().to_string();
        app.settings.library_trees.insert(
            account,
            crate::library_tree::LibraryTree {
                rows: crate::library_tree::seed(
                    &[LIKED_SONGS_KEY.into()],
                    &[],
                    &app.settings.sidebar_order,
                ),
                ..Default::default()
            },
        );
        app.settings
            .library_sort
            .insert(Filter::Albums, LibrarySort::Local);
        let restored: Settings =
            serde_json::from_str(&serde_json::to_string(&app.settings).unwrap()).unwrap();
        assert_eq!(restored, app.settings);
        app.backend.shutdown();
    }

    #[test]
    fn dropping_at_the_end_of_the_pin_block_keeps_the_item_pinned() {
        let mut app = app("pin-boundary");
        // Pins live in Spotify's order.
        app.settings
            .library_sort
            .insert(Filter::Playlists, LibrarySort::Spotify);
        app.settings.pinned_contexts = [uri("d"), uri("a")].to_vec();
        let mut entries = rows(&app);
        entries.push(liked_entry(&app));
        order_entries(
            &app,
            Filter::Playlists,
            selected_sort(&app, Filter::Playlists),
            &mut entries,
        );

        drop_playlist_row(&mut app, &entries, 3, 3, LIKED_SONGS_KEY);
        apply_actions(&mut app);

        assert_eq!(
            app.settings.library_pins(),
            [uri("d"), uri("a"), LIKED_SONGS_KEY.into()]
        );
        app.backend.shutdown();
    }

    /// Liked Songs follows recent play like the other rows, and Spotify's
    /// order puts it first, where Spotify's own apps show it.
    #[test]
    fn liked_songs_follows_recent_play_and_comes_first_in_spotifys_order() {
        use crate::player::RootlistEntry::{FolderEnd, FolderStart, Playlist};
        let mut app = app("liked-sorts");
        app.settings.liked_songs_pinned = false;
        app.recent_contexts = vec![
            uri("a"),
            format!("spotify:user:{}:collection", app.user_id().unwrap()),
            uri("c"),
        ];
        app.settings
            .library_sort
            .insert(Filter::Playlists, LibrarySort::RecentlyPlayed);
        let keys: Vec<String> = projected(&app, "")
            .iter()
            .map(|entry| entry.ordering_key().to_string())
            .collect();
        assert_eq!(
            keys,
            [
                uri("a"),
                LIKED_SONGS_KEY.into(),
                uri("c"),
                uri("b"),
                uri("d")
            ]
        );
        app.rootlist = vec![
            FolderStart {
                id: "folder".into(),
                name: "Folder".into(),
            },
            Playlist(uri("c")),
            FolderEnd,
            Playlist(uri("a")),
        ];
        app.collapsed_folders = vec!["folder".into()];
        let mut entries = vec![liked_entry(&app)];
        folder_rows(&app, "", &mut entries);
        order_entries(&app, Filter::Playlists, LibrarySort::Spotify, &mut entries);
        assert!(entries[0].liked);
        assert_eq!(entries[0].depth, 0);
        app.backend.shutdown();
    }
}
