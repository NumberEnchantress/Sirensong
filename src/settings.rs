//! User preferences, stored as one readable JSON file.

use std::path::Path;

use serde::{Deserialize, Serialize};

/// Local Library identity only. Never sent to Spotify as a context URI.
pub const LIKED_SONGS_KEY: &str = "spotifast:liked-songs";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LibraryShelf {
    #[default]
    Playlists,
    Albums,
    Artists,
    Podcasts,
}

/// What Sirensong does when its custom order and Spotify's both changed
/// while apart.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LibraryConflicts {
    /// Show both and let the listener choose.
    #[default]
    Ask,
    /// Take Spotify's arrangement.
    Spotify,
    /// Keep Sirensong's and send it to Spotify.
    Local,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LibrarySort {
    Library,
    RecentlyPlayed,
    Name,
    RecentlyAdded,
    Local,
    Spotify,
}

impl LibrarySort {
    pub fn supports(self, shelf: LibraryShelf) -> bool {
        match self {
            Self::RecentlyPlayed | Self::Name | Self::Library => true,
            Self::RecentlyAdded => matches!(shelf, LibraryShelf::Albums | LibraryShelf::Podcasts),
            // Sirensong's own order holds every kind; Spotify's holds playlists.
            Self::Local => true,
            Self::Spotify => shelf == LibraryShelf::Playlists,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ThemeChoice {
    Dark,
    Light,
    #[default]
    System,
}

/// How the tray icon is drawn on Linux and Windows: in colour, or white or
/// black to match the panel. The macOS menu bar always gets the template
/// image, which it draws black or white to match itself.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TrayIcon {
    #[default]
    Colour,
    White,
    Black,
}

/// Whether a Home shelf is drawn. Hidden shelves still refresh normally.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct HomeShelfSettings {
    pub visible: bool,
}

impl Default for HomeShelfSettings {
    fn default() -> Self {
        Self { visible: true }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct HomeSettings {
    pub made_for_you: HomeShelfSettings,
    pub recommendations: HomeShelfSettings,
    /// Home shows a map of the playlists in place of its shelves.
    pub playlist_map: bool,
    /// How the map draws the folders: on Home, and in the Library too while
    /// `same_map_layout` is on or it has no layout of its own.
    pub map_layout: MapLayout,
    /// How the Library's own map draws the folders, when it differs.
    pub sidebar_map_layout: Option<MapLayout>,
    /// Choosing Tree or Circles in one place chooses it in both.
    pub same_map_layout: bool,
    /// The Library may show its map while Home shows one too; off, the
    /// Library shows its rows or cards while Home's map is on screen.
    pub both_maps: bool,
    /// What the map does with the rest while a folder is open.
    pub map_folder: MapFocus,
    /// What the map does with what the Library's filters leave out.
    pub map_filters: MapFocus,
    /// Each node's size follows the time listened to it, by the plays kept.
    pub map_listening: bool,
    /// While a map is open, the Library's search box sits above it.
    pub map_search: bool,
    /// The search marks what matches on the map, leaving the rest in
    /// place; off, it is one of the filters Zoom in and Only selected act on.
    pub map_highlight: bool,
    /// The map turns about the pointer, and about its middle with Alt
    /// held; off, the other way round.
    pub map_turn_at_pointer: bool,
    /// Ctrl and the wheel turn the map clockwise and Shift counter-
    /// clockwise; off, the other way round.
    pub map_turn_reversed: bool,
    /// Alt chooses the pointer only while held; off, each press switches
    /// between the centre node and the pointer.
    pub map_alt_hold: bool,
    /// How the relation graph measures relations.
    pub map_relation: RelationMode,
    /// In Tree and Circles, nodes grow the nearer the centre they sit, so
    /// the map fills its room rather than leaving it mostly empty.
    pub map_bigger_near_centre: bool,
    /// In Tree and Circles, folders are coloured parts of the map, each
    /// with its own share of the rainbow, rather than plain nodes.
    pub map_folder_bands: bool,
    /// With folders in colour, each folder's band is filled in behind it,
    /// out to the edge; off, only the tree itself takes the colours.
    pub map_folder_backgrounds: bool,
    /// Those bands end just past what the folder holds, not at the edge.
    pub map_folder_fit: bool,
    /// The branch of what lies in no folder has a box behind it, white on
    /// a dark theme and black on a light one.
    pub map_loose_box: bool,
    /// In the tree, what lies loose beside folders takes a branch of its
    /// own, with no name or node, rather than gathering round its folder.
    pub map_loose_branch: bool,
    /// That branch is shorter, nearer the root than the folders beside it.
    pub map_loose_near: bool,
    /// How the tree lays out what a folder holds.
    pub map_leaves: MapLeaves,
    /// The shape of the map's playlists and folders.
    pub map_node_shape: MapNodeShape,
    /// The map's colours start from the top of the Library rather than
    /// from the open folder.
    pub map_absolute_colours: bool,
    /// The Library's folders are marked in the map's colours.
    pub sidebar_folder_colours: bool,
}

impl Default for HomeSettings {
    fn default() -> Self {
        Self {
            made_for_you: HomeShelfSettings::default(),
            recommendations: HomeShelfSettings::default(),
            playlist_map: false,
            map_layout: MapLayout::default(),
            sidebar_map_layout: None,
            same_map_layout: false,
            both_maps: false,
            map_folder: MapFocus::default(),
            map_filters: MapFocus::default(),
            map_listening: false,
            map_search: true,
            map_highlight: true,
            map_turn_at_pointer: false,
            map_turn_reversed: false,
            map_alt_hold: false,
            map_relation: RelationMode::Absolute,
            map_bigger_near_centre: true,
            map_folder_bands: true,
            map_folder_backgrounds: true,
            map_folder_fit: false,
            map_loose_box: false,
            map_loose_branch: true,
            map_loose_near: false,
            map_leaves: MapLeaves::default(),
            map_node_shape: MapNodeShape::default(),
            map_absolute_colours: false,
            sidebar_folder_colours: true,
        }
    }
}

/// Vacuum's choices, as the Unfamiliar Sounds extension's settings.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct VacuumSettings {
    /// Vacuum is switched on.
    pub on: bool,
    /// Artist biographies show "???"; off, they show with known names
    /// swapped.
    pub hide_artist_descriptions: bool,
    /// Playlist descriptions likewise.
    pub hide_playlist_descriptions: bool,
    /// Spotify's own theme playlists keep their real titles.
    pub show_theme_titles: bool,
    /// Your own name and picture are replaced too.
    pub replace_own_profile: bool,
    /// Your own playlists' titles, descriptions and covers are replaced too.
    pub replace_own_playlists: bool,
    /// Pages about a person or popularity show a notice instead.
    pub hide_pages: bool,
    /// Play and follower counts, monthly listeners and an artist's Popular
    /// songs are hidden too; off, they show with Vacuum on.
    pub hide_popularity: bool,
    /// Where pictures come from.
    pub pictures: crate::vacuum::gate::Pictures,
    /// A seed of your own; none uses the seed everyone shares.
    pub seed: Option<String>,
}

impl Default for VacuumSettings {
    fn default() -> Self {
        Self {
            on: false,
            hide_artist_descriptions: true,
            hide_playlist_descriptions: true,
            show_theme_titles: false,
            replace_own_profile: false,
            replace_own_playlists: false,
            hide_pages: true,
            hide_popularity: false,
            pictures: crate::vacuum::gate::Pictures::Museums,
            seed: None,
        }
    }
}

impl VacuumSettings {
    pub fn options(&self) -> crate::vacuum::gate::Options {
        crate::vacuum::gate::Options {
            hide_artist_descriptions: self.hide_artist_descriptions,
            hide_playlist_descriptions: self.hide_playlist_descriptions,
            show_theme_titles: self.show_theme_titles,
            replace_own_profile: self.replace_own_profile,
            replace_own_playlists: self.replace_own_playlists,
            hide_pages: self.hide_pages,
            hide_popularity: self.hide_popularity,
            pictures: self.pictures,
        }
    }
}

/// Which optional items the menus show; each is shown by default.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct MenuItems {
    /// Pin to top and Unpin.
    pub pin: bool,
    /// Go to song, playlist, album or artist radio.
    pub radio: bool,
    /// Open in Spotify.
    pub open_in_spotify: bool,
}

impl Default for MenuItems {
    fn default() -> Self {
        Self {
            pin: true,
            radio: true,
            open_in_spotify: true,
        }
    }
}

/// A panel that can stand beside the page.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SidePanel {
    Library,
    Queue,
    Lyrics,
    Friends,
}

impl SidePanel {
    pub const ALL: [Self; 4] = [Self::Library, Self::Queue, Self::Lyrics, Self::Friends];

    /// The id its egui panel is drawn under. The Library showing the map
    /// has a panel of its own, `sidebar-map`.
    pub fn id(self) -> &'static str {
        match self {
            Self::Library => "sidebar",
            Self::Queue => "queue-panel",
            Self::Lyrics => "lyrics-panel",
            Self::Friends => "friends-panel",
        }
    }
}

/// The edge of the window a side panel stands at.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PanelEdge {
    Left,
    #[default]
    Right,
}

/// Where a side panel stands: its edge, and, by its place in
/// [`Settings::side_panels`], its order along it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct PanelPlace {
    pub panel: SidePanel,
    #[serde(default)]
    pub edge: PanelEdge,
}

/// Every side panel once, in the order kept, the first nearest its edge of
/// the window. One missing, from an older file, stands at the right after
/// the rest; the Library stands at the left edge, where it always was.
pub fn side_panel_places(kept: &[PanelPlace]) -> Vec<PanelPlace> {
    let mut places: Vec<PanelPlace> = Vec::with_capacity(SidePanel::ALL.len());
    for place in kept {
        if !places.iter().any(|held| held.panel == place.panel) {
            places.push(*place);
        }
    }
    for panel in SidePanel::ALL {
        if places.iter().any(|held| held.panel == panel) {
            continue;
        }
        if panel == SidePanel::Library {
            let edge = PanelEdge::Left;
            places.insert(0, PanelPlace { panel, edge });
        } else {
            let edge = PanelEdge::Right;
            places.push(PanelPlace { panel, edge });
        }
    }
    places
}

/// `places` with `panel` moved to `edge`, before the `index`th of the other
/// panels already there, counted from the window's edge, or after them all.
pub fn place_side_panel(
    places: &[PanelPlace],
    panel: SidePanel,
    edge: PanelEdge,
    index: usize,
) -> Vec<PanelPlace> {
    let mut places: Vec<PanelPlace> = side_panel_places(places)
        .into_iter()
        .filter(|place| place.panel != panel)
        .collect();
    let at = places
        .iter()
        .enumerate()
        .filter(|(_, place)| place.edge == edge)
        .nth(index)
        .map_or(places.len(), |(at, _)| at);
    places.insert(at, PanelPlace { panel, edge });
    places
}

/// The smallest and largest [`Settings::lyrics_scale`].
pub const LYRICS_SCALE: std::ops::RangeInclusive<f32> = 0.6..=2.5;

/// `kept` as a lyrics scale: inside [`LYRICS_SCALE`], and the usual size
/// for anything unreadable.
pub fn lyrics_scale(kept: f32) -> f32 {
    if kept.is_finite() {
        kept.clamp(*LYRICS_SCALE.start(), *LYRICS_SCALE.end())
    } else {
        1.0
    }
}

/// How many colours [`Settings::recent_colours`] keeps.
pub const RECENT_COLOURS: usize = 8;

/// `colour` first among the `recent` colours, as `#RRGGBB` in capitals:
/// once only, whatever case it was in before, and never more than
/// [`RECENT_COLOURS`] of them. Anything that is not such a colour is left
/// out.
pub fn remember_colour(recent: &mut Vec<String>, colour: &str) {
    let digits = colour.trim().trim_start_matches('#');
    if digits.len() != 6 || !digits.chars().all(|c| c.is_ascii_hexdigit()) {
        return;
    }
    let colour = format!("#{}", digits.to_ascii_uppercase());
    recent.retain(|kept| !kept.eq_ignore_ascii_case(&colour));
    recent.insert(0, colour);
    recent.truncate(RECENT_COLOURS);
}

/// A palette saved on the Colors page (round 173): a name, and the colors
/// of their own it gives folders and playlists, as `#RRGGBB` under the keys
/// of [`Settings::item_colours`].
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct SavedPalette {
    /// Its own number, which stays when it is renamed; never 0 once
    /// loaded ([`Settings::number_palettes`]).
    pub id: u64,
    pub name: String,
    pub colours: std::collections::BTreeMap<String, String>,
}

/// The palette in use, by its number; anything else kept there reads as
/// none.
fn palette_in_use<'de, D: serde::Deserializer<'de>>(
    deserializer: D,
) -> Result<Option<u64>, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Kept {
        Id(u64),
        Other(serde::de::IgnoredAny),
    }
    Ok(match Option::<Kept>::deserialize(deserializer)? {
        Some(Kept::Id(id)) => Some(id),
        Some(Kept::Other(_)) | None => None,
    })
}

/// How one pane shows the Library: as rows, cards or the map, and the
/// map's layout when it has one of its own.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct LibraryLook {
    pub grid: bool,
    pub map: bool,
    pub map_layout: Option<MapLayout>,
}

/// How the Home map draws the Library's folders.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MapLayout {
    /// A round tree: each level of folders a ring further from the centre.
    #[default]
    Tree,
    /// Each folder a circle around all it holds.
    Circles,
    /// The playlists alone, placed by the songs they share: related ones
    /// joined and closer, the more they share.
    Graph,
}

/// How the relation graph measures two playlists' relation.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RelationMode {
    /// The number of songs they share.
    #[default]
    Absolute,
    /// The average of the share of each that the other holds.
    Relative,
}

/// What the Home map does with what lies outside its focus, the open
/// folder or what the Library's filters list: zooms in past it, or leaves
/// it out.
/// How the tree lays out the playlists a folder holds.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MapLeaves {
    /// In a line from the centre out, in the Library's order; one too long
    /// for a line in rows that fill the folder's slice.
    #[default]
    Line,
    /// In rows across the folder's slice, with room for their names.
    Grid,
    /// Packed close round where the folder's branch ends.
    Clump,
}

/// How the Shuffle button orders a context's songs when playback is on
/// this computer. Other devices always use their own shuffle.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ShuffleMode {
    /// The engine's own shuffle, as Spotify does it.
    #[default]
    Spotify,
    /// Every order of the songs equally likely, drawn fresh each time
    /// round.
    Even,
    /// Sirensong's own order, by `ShuffleRules`.
    Custom,
}

/// Which songs the Custom shuffle brings up sooner.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ShuffleFavour {
    #[default]
    None,
    /// Songs played least often in the listening history.
    RarelyPlayed,
    /// Songs added to the playlist or Liked Songs longest ago.
    LongAgoAdded,
    /// Songs in Liked Songs.
    Liked,
}

/// The Custom shuffle's rules. Read leniently: a rule this version does
/// not understand keeps its default, and the others stay.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct ShuffleRules {
    /// No two songs by the same artist in a row where it can be helped.
    pub spread_artists: bool,
    /// No two songs from the same album in a row where it can be helped.
    pub spread_albums: bool,
    /// How strongly songs played lately are kept towards the end, 0 to 100.
    pub hold_back: u8,
    pub favour: ShuffleFavour,
    /// An album's songs stay together, in the album's order; the albums
    /// are shuffled.
    pub albums_together: bool,
    /// The same order every time for the same songs, from `seed`.
    pub repeatable: bool,
    pub seed: u64,
}

impl Default for ShuffleRules {
    fn default() -> Self {
        Self {
            spread_artists: true,
            spread_albums: false,
            hold_back: 50,
            favour: ShuffleFavour::None,
            albums_together: false,
            repeatable: false,
            seed: 1,
        }
    }
}

impl<'de> Deserialize<'de> for ShuffleRules {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        fn read<T: serde::de::DeserializeOwned>(
            map: &serde_json::Map<String, serde_json::Value>,
            key: &str,
            slot: &mut T,
        ) {
            if let Some(value) = map.get(key)
                && let Ok(read) = T::deserialize(value)
            {
                *slot = read;
            }
        }
        let value = serde_json::Value::deserialize(deserializer)?;
        let mut rules = Self::default();
        if let Some(map) = value.as_object() {
            read(map, "spread_artists", &mut rules.spread_artists);
            read(map, "spread_albums", &mut rules.spread_albums);
            read(map, "hold_back", &mut rules.hold_back);
            read(map, "favour", &mut rules.favour);
            read(map, "albums_together", &mut rules.albums_together);
            read(map, "repeatable", &mut rules.repeatable);
            read(map, "seed", &mut rules.seed);
        }
        rules.hold_back = rules.hold_back.min(100);
        Ok(rules)
    }
}

/// Reads a setting, or its default when the file holds a value this
/// version does not understand, so that one odd value cannot reset every
/// setting.
fn lenient<'de, D, T>(deserializer: D) -> Result<T, D::Error>
where
    D: serde::Deserializer<'de>,
    T: serde::de::DeserializeOwned + Default,
{
    let value = serde_json::Value::deserialize(deserializer)?;
    Ok(T::deserialize(value).unwrap_or_default())
}

/// The shape of the map's playlists and folders: circles, squares, or
/// squares with rounded corners.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MapNodeShape {
    #[default]
    Circle,
    Square,
    Rounded,
}

impl MapNodeShape {
    /// The corner of a node `half` across from its centre to its side:
    /// all of it for a circle.
    pub fn corner(self, half: f32) -> f32 {
        match self {
            Self::Circle => half,
            Self::Square => 0.0,
            Self::Rounded => half * 0.3,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MapFocus {
    #[default]
    Zoom,
    Only,
}

/// Whether the top bar counts the requests sent to Spotify, and how.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RequestCounter {
    #[default]
    Off,
    /// As a percentage.
    Percent,
    /// As a percentage on a small bar.
    Bar,
}

/// How long what came from Spotify is kept on this computer unused.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum KeepLevel {
    /// 60 days.
    #[default]
    Standard,
    /// 180 days.
    More,
    /// For good.
    Everything,
}

impl KeepLevel {
    pub const ALL: [Self; 3] = [Self::Standard, Self::More, Self::Everything];

    /// How long a copy may go unused before it goes; `None` is for good.
    pub fn unused_for(self) -> Option<std::time::Duration> {
        let days = |days: u64| std::time::Duration::from_secs(days * 24 * 60 * 60);
        match self {
            Self::Standard => Some(days(60)),
            Self::More => Some(days(180)),
            Self::Everything => None,
        }
    }

    pub fn label(self, locale: crate::i18n::Locale) -> std::borrow::Cow<'static, str> {
        use crate::i18n::gettext;
        match self {
            // Translators: A choice of the setting Keep on this computer: for 60 days unused.
            Self::Standard => gettext(locale, "Standard"),
            // Translators: A choice of the setting Keep on this computer: for 180 days unused.
            Self::More => gettext(locale, "Keep more"),
            // Translators: A choice of the setting Keep on this computer: for good.
            Self::Everything => gettext(locale, "Everything"),
        }
    }
}

/// When a downloaded update installs on its own (Settings > System >
/// Install updates). Installing restarts Sirensong.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UpdateWhen {
    /// As soon as it is downloaded, even mid-song.
    RightAway,
    /// When a song ends or is skipped, or once playback has been paused a
    /// while.
    BetweenSongs,
    /// Once playback has been paused (or nothing has played) a while.
    #[default]
    WhenPaused,
    /// Never on its own: the update window and About offer it.
    Off,
}

impl UpdateWhen {
    pub const ALL: [Self; 4] = [
        Self::RightAway,
        Self::BetweenSongs,
        Self::WhenPaused,
        Self::Off,
    ];

    pub fn label(self, locale: crate::i18n::Locale) -> std::borrow::Cow<'static, str> {
        use crate::i18n::gettext;
        match self {
            // Translators: A choice of the setting Install updates: as soon as the update is downloaded.
            Self::RightAway => gettext(locale, "Right away"),
            // Translators: A choice of the setting Install updates: when a song ends.
            Self::BetweenSongs => gettext(locale, "Between songs"),
            // Translators: A choice of the setting Install updates: while playback is paused.
            Self::WhenPaused => gettext(locale, "When paused"),
            Self::Off => gettext(locale, "Off"),
        }
    }
}

/// When reads a public API covers go over the playback session instead,
/// under Spotify's own client ID. Only the listener chooses it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MoreSessionReads {
    #[default]
    Off,
    /// Only a kind of read whose quota Spotify says is spent, and only until
    /// that hold ends.
    WhenRefused,
    /// The queue, library checks, song details and the playlist library at
    /// all times, and the rest as for `WhenRefused`.
    Always,
}

impl MoreSessionReads {
    pub const ALL: [Self; 3] = [Self::Off, Self::WhenRefused, Self::Always];

    pub fn label(self, locale: crate::i18n::Locale) -> std::borrow::Cow<'static, str> {
        use crate::i18n::gettext;
        match self {
            Self::Off => gettext(locale, "Off"),
            // Translators: A choice of the setting Read more through the player's connection: only what Spotify refuses the listener's own app.
            Self::WhenRefused => gettext(locale, "When Spotify refuses"),
            // Translators: A choice of the setting Read more through the player's connection.
            Self::Always => gettext(locale, "Always"),
        }
    }
}

/// The fewest and the most songs the queue may go unread for.
pub const QUEUE_REFRESH_SONGS: std::ops::RangeInclusive<u32> = 2..=20;

/// `songs` within [`QUEUE_REFRESH_SONGS`].
pub fn queue_refresh_songs(songs: u32) -> u32 {
    songs.clamp(*QUEUE_REFRESH_SONGS.start(), *QUEUE_REFRESH_SONGS.end())
}

/// Which end of the player bar the play buttons stand at: shuffle,
/// previous, play, next and repeat. At the left, the seek bar takes the
/// middle of the bar and can be as tall as it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TransportSide {
    #[default]
    Left,
    Right,
}

/// A part of a computer's player bar, which can be hidden and moved along
/// it (round 179). The phone's stacked bar keeps its own.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum BarItem {
    /// Shuffle, previous, play, next and repeat, as one block.
    Transport,
    Heart,
    /// The add button, beside the heart.
    Add,
    Cover,
    /// The song's title and artists.
    Words,
    Seek,
    /// The volume triangle.
    Volume,
    /// The mute tile.
    Mute,
    /// The volume's percent box: shown as `volume_box` says.
    Percent,
}

impl BarItem {
    /// Every part, in the order the checklists show them.
    pub const ALL: [BarItem; 9] = [
        BarItem::Transport,
        BarItem::Heart,
        BarItem::Add,
        BarItem::Cover,
        BarItem::Words,
        BarItem::Seek,
        BarItem::Volume,
        BarItem::Mute,
        BarItem::Percent,
    ];

    /// The bar's parts left to right as they stand with the play buttons
    /// at `side`, as before round 179.
    pub fn defaults(side: TransportSide) -> [BarItem; 9] {
        match side {
            TransportSide::Left => Self::ALL,
            TransportSide::Right => [
                BarItem::Heart,
                BarItem::Add,
                BarItem::Cover,
                BarItem::Words,
                BarItem::Seek,
                BarItem::Volume,
                BarItem::Mute,
                BarItem::Percent,
                BarItem::Transport,
            ],
        }
    }
}

/// One part of the player bar as arranged: whether it shows, and, when it
/// was dropped with Snap to places off, where its middle stands, as a share
/// of the bar's width from its left. Such a part is lifted out of the row
/// and the others close up.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct BarSlot {
    pub item: BarItem,
    #[serde(default = "shown_by_default")]
    pub shown: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub free: Option<f32>,
}

fn shown_by_default() -> bool {
    true
}

impl BarSlot {
    pub fn new(item: BarItem) -> Self {
        Self {
            item,
            shown: true,
            free: None,
        }
    }
}

/// The bar's parts as they stand with the play buttons at `side`, all
/// shown, in the row.
pub fn bar_default(side: TransportSide) -> Vec<BarSlot> {
    BarItem::defaults(side).map(BarSlot::new).to_vec()
}

/// `saved` made whole: a part named twice keeps its first place, a place
/// dropped where it is stays inside the bar, and a part it lacks (one this
/// version added, say) comes in at its place in `side`'s default, after
/// the nearest part before it there.
pub fn bar_normalized(saved: &[BarSlot], side: TransportSide) -> Vec<BarSlot> {
    let mut slots: Vec<BarSlot> = Vec::with_capacity(BarItem::ALL.len());
    for slot in saved {
        if slots.iter().any(|kept| kept.item == slot.item) {
            continue;
        }
        let free = slot
            .free
            .filter(|share| share.is_finite())
            .map(|share| share.clamp(0.0, 1.0));
        slots.push(BarSlot { free, ..*slot });
    }
    let defaults = BarItem::defaults(side);
    for (index, item) in defaults.iter().enumerate() {
        if slots.iter().any(|kept| kept.item == *item) {
            continue;
        }
        let at = defaults[..index]
            .iter()
            .rev()
            .find_map(|before| slots.iter().position(|kept| kept.item == *before))
            .map_or(0, |found| found + 1);
        slots.insert(at, BarSlot::new(*item));
    }
    slots
}

/// Reads the arranged player bar, leaving out any part this version does
/// not know, so that one odd entry keeps the rest; anything but a list is
/// the default.
fn lenient_bar_layout<'de, D>(deserializer: D) -> Result<Option<Vec<BarSlot>>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let value = serde_json::Value::deserialize(deserializer)?;
    Ok(value.as_array().map(|list| {
        list.iter()
            .filter_map(|entry| BarSlot::deserialize(entry).ok())
            .collect()
    }))
}

/// Where the waveform seek bar stands in its room while it takes a third
/// of it (not full width): at the left, in the middle as before round 177,
/// or at the right, with the times beside it wherever it is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum WaveformPlace {
    Left,
    #[default]
    Center,
    Right,
}

/// The player bar's height, in points: what it opens at, and the least and
/// most it can be dragged to. The most is also kept to a third of the
/// window.
pub const PLAYER_BAR_HEIGHTS: (f32, std::ops::RangeInclusive<f32>) = (112.0, 72.0..=320.0);

/// What moves behind the player bar's controls.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PlayerBarVis {
    #[default]
    Off,
    Spectrum,
    Waveform,
    /// The spectrum with the waveform over it.
    Both,
}

impl PlayerBarVis {
    /// The mode a click on the player bar moves to: spectrum, waveform,
    /// both, then off, as Winamp's visualizer cycles.
    pub fn next(self) -> Self {
        match self {
            Self::Off => Self::Spectrum,
            Self::Spectrum => Self::Waveform,
            Self::Waveform => Self::Both,
            Self::Both => Self::Off,
        }
    }

    /// The kind Shift+V moves to: as a click does, but past Off, which
    /// Shift+V never picks.
    pub fn next_shown(self) -> Self {
        match self.next() {
            Self::Off => Self::Spectrum,
            next => next,
        }
    }

    /// Whether the spectrum's bars are drawn.
    pub fn spectrum(self) -> bool {
        matches!(self, Self::Spectrum | Self::Both)
    }

    /// Whether the waveform's line is drawn.
    pub fn waveform(self) -> bool {
        matches!(self, Self::Waveform | Self::Both)
    }
}

/// How the player bar's visualizer and the waveform seek bar share the bar.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum VisWithWave {
    /// The visualizer fades out around the seek bar. A thin band along the
    /// bar's top edge was a third look until round 142; settings saved with
    /// it read as this one.
    #[default]
    #[serde(alias = "edge")]
    Fade,
    /// No visualizer behind the seek bar: its bars near the playhead move
    /// with the sound instead.
    Strip,
}

/// Mini-player visualizer mode.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum VisMode {
    #[default]
    Bars,
    Scope,
    Off,
}

impl VisMode {
    /// Next mode in the display's click cycle.
    pub fn next(self) -> Self {
        match self {
            Self::Bars => Self::Scope,
            Self::Scope => Self::Off,
            Self::Off => Self::Bars,
        }
    }
}

/// The interface language: the operating system's, or one chosen in Settings.
///
/// Stored as `"system"` or a locale tag such as `"es"` or `"pt-BR"`. A file
/// without the field follows the system; a tag this version does not carry
/// also follows the system, rather than making the whole file unreadable.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LanguageChoice {
    #[default]
    System,
    Locale(crate::i18n::Locale),
}

impl LanguageChoice {
    /// The locale the interface is drawn in.
    pub fn resolve(self) -> crate::i18n::Locale {
        match self {
            Self::System => crate::i18n::Locale::from_system(),
            Self::Locale(locale) => locale,
        }
    }
}

impl Serialize for LanguageChoice {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(match self {
            Self::System => "system",
            Self::Locale(locale) => locale.tag(),
        })
    }
}

impl<'de> Deserialize<'de> for LanguageChoice {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let value = serde_json::Value::deserialize(deserializer)?;
        Ok(value
            .as_str()
            .and_then(crate::i18n::Locale::from_tag)
            .map_or(Self::System, Self::Locale))
    }
}

impl ThemeChoice {
    pub const ALL: [ThemeChoice; 3] = [Self::System, Self::Light, Self::Dark];

    pub fn label(self, locale: crate::i18n::Locale) -> std::borrow::Cow<'static, str> {
        use crate::i18n::{gettext, pgettext};
        match self {
            Self::Dark => pgettext(locale, "theme", "Dark"),
            Self::Light => pgettext(locale, "theme", "Light"),
            Self::System => gettext(locale, "Follow system"),
        }
    }
}

/// How outbound HTTP traffic reaches the network.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ProxyMode {
    /// No proxy, ignoring environment and OS proxy settings.
    Off,
    /// Environment variables and, on macOS and Windows, the OS proxy.
    #[default]
    System,
    /// A configured HTTP proxy.
    Http,
    /// A configured SOCKS5 proxy.
    Socks,
}

impl ProxyMode {
    pub const ALL: [ProxyMode; 4] = [Self::Off, Self::System, Self::Http, Self::Socks];

    pub fn label(self, locale: crate::i18n::Locale) -> std::borrow::Cow<'static, str> {
        use crate::i18n::pgettext;
        match self {
            Self::Off => pgettext(locale, "proxy", "Off"),
            Self::System => pgettext(locale, "proxy", "System"),
            Self::Http => "HTTP".into(),
            Self::Socks => "SOCKS5".into(),
        }
    }

    pub fn is_manual(self) -> bool {
        matches!(self, Self::Http | Self::Socks)
    }
}

/// Only confirmed proxy preferences are written with other settings. The
/// password stays in memory and the protected store, never in this snapshot.
#[derive(Clone, PartialEq, Eq)]
pub struct ProxyPreferences {
    mode: ProxyMode,
    host: String,
    port: String,
    username: String,
}

impl ProxyPreferences {
    pub fn apply_to(&self, settings: &mut Settings) {
        settings.proxy_mode = self.mode;
        settings.proxy_host.clone_from(&self.host);
        settings.proxy_port.clone_from(&self.port);
        settings.proxy_username.clone_from(&self.username);
    }
}

/// An equalizer preset saved by name: the preamp and the ten bands, so a
/// headphone correction curve keeps the headroom it needs.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct UserEqPreset {
    pub name: String,
    #[serde(default)]
    pub preamp_db: f32,
    pub bands_db: [f32; 10],
}

fn proxy_mode_is_system(mode: &ProxyMode) -> bool {
    *mode == ProxyMode::System
}

/// How often the banner suggesting a personal app has appeared. It shows at
/// most once a day, and never again after the listener closed it
/// [`SlowAppBanner::MAX_DISMISSALS`] times.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct SlowAppBanner {
    /// When it last appeared, as an RFC 3339 timestamp.
    pub shown_at: Option<String>,
    /// How many times the listener closed it.
    pub dismissals: u8,
}

impl SlowAppBanner {
    pub const MAX_DISMISSALS: u8 = 3;
}

#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// Run the optional, separately downloaded Spotify Soloist player.
    pub soloist_enabled: bool,
    /// The Spotify Connect name other devices see.
    pub device_name: String,
    /// Whether `device_name` has been looked at for Spotifast's name, which
    /// is done once: a name typed since stays as typed.
    pub device_name_checked: bool,
    /// 96, 160, or 320 kbps.
    pub bitrate: u16,
    pub normalisation: bool,
    pub autoplay: bool,
    pub gapless: bool,
    /// Whether a right click (or a long touch) on the Shuffle button
    /// opens a menu of the shuffle modes.
    #[serde(deserialize_with = "lenient")]
    pub shuffle_menu: bool,
    /// How Shuffle orders the songs when playing on this computer.
    #[serde(deserialize_with = "lenient")]
    pub shuffle_mode: ShuffleMode,
    pub shuffle_rules: ShuffleRules,
    /// The output local playback uses: the id of a device
    /// `fastframe_audio::output_devices` lists, or `None` for the system
    /// default. Files from 0.13.3 and earlier may hold a device's name instead; see
    /// `crate::sink::Saved`. The `audio_backend` they may also hold is
    /// ignored: fastframe-audio is the only output.
    pub audio_device: Option<String>,
    /// Windows output buffer in milliseconds. Smaller values may click under
    /// load; larger values delay playback controls.
    /// See [`crate::sink::DEFAULT_BUFFER_MS`].
    #[serde(default = "default_buffer_ms")]
    pub audio_buffer_ms: u32,
    pub audio_cache: bool,
    pub audio_cache_mb: u64,
    /// The folder, searched with its subfolders, that a playlist's
    /// `spotify:local:` songs play from; `None` plays none. With several
    /// folders, the first, for versions that know only one.
    pub local_files_folder: Option<String>,
    /// The folders local files play from, each searched with its
    /// subfolders, in the order added. Empty in settings from before
    /// several folders, which keep `local_files_folder`.
    pub local_files_folders: Vec<String>,
    /// Songs were added one at a time: their copies, in Spotifast's own
    /// folder, play with the folders.
    pub local_files_added: bool,
    pub theme: ThemeChoice,
    /// The interface language; older files without it follow the system.
    pub language: LanguageChoice,
    /// Filename selected from the local themes directory.
    pub custom_theme: Option<String>,
    /// Last accepted appearance, retained if its source file becomes unavailable.
    #[serde(
        default,
        deserialize_with = "fastframe_theme::read_cached_theme",
        skip_serializing_if = "Option::is_none"
    )]
    pub custom_theme_cache: Option<crate::theme::CustomTheme>,
    /// Last detected system palette, so following Omarchy survives a restart.
    #[serde(
        default,
        deserialize_with = "fastframe_theme::read_cached_theme",
        skip_serializing_if = "Option::is_none"
    )]
    pub system_theme_cache: Option<crate::theme::CustomTheme>,
    /// The palettes Follow system shows in light and in dark mode, each with
    /// its last accepted colours; empty slots are Spotifast's own Light and
    /// Dark, as before this setting existed.
    #[serde(skip_serializing_if = "fastframe_theme::Pair::is_default")]
    pub theme_pair: crate::theme::ThemePair,
    pub home: HomeSettings,
    /// Tint the interface with the colour of the playing album's art.
    pub accent_from_art: bool,
    /// A spectrum or waveform of the playing song behind the player bar.
    pub player_bar_vis: PlayerBarVis,
    /// Allow clicks on the player bar background to cycle visualizer modes.
    pub player_bar_vis_click: bool,
    /// The music as a thin skyline along the player bar's top edge, rising
    /// into the page above it and fading out within 40 points, while a song
    /// plays here and the window is in front. Nothing is drawn, and no frame
    /// asked for, while it is paused, hidden or behind another window. On by
    /// default.
    pub horizon_glow: bool,
    /// When the pointer has been still for a few seconds while a song plays
    /// here and the window is in front, the player bar's controls dim and the
    /// whole bar shows the music; they come straight back when the pointer
    /// moves or a key is pressed. Off by default.
    pub idle_stage: bool,
    /// How the player bar's visualizer and the waveform seek bar share the
    /// bar, while both are shown.
    pub vis_with_wave: VisWithWave,
    /// The seek bar drawn as the playing song's waveform, coloured by its
    /// low and high sound, as heard here and kept on this computer. On by
    /// default since round 109.
    pub waveform_seek: bool,
    /// Whether the waveform seek bar has been switched on once for settings
    /// saved while it was off by default: it is done once, so a person who
    /// turns it off afterwards keeps it off.
    pub waveform_seek_offered: bool,
    /// The waveform seek bar in the rainbow, from red for bass to blue for
    /// treble, as before round 113, rather than in the visualizers' colours.
    pub waveform_rainbow: bool,
    /// The seek bar as wide as the room between the song and the volume, as
    /// before round 162, rather than a third of it, centred, with the times
    /// beside it. Off by default.
    pub waveform_full_width: bool,
    /// Where the waveform seek bar stands while it takes a third of its
    /// room. In the middle by default.
    #[serde(deserialize_with = "lenient")]
    pub waveform_place: WaveformPlace,
    /// A soft box of the bar's own colour behind each group of the player
    /// bar's controls (the play buttons, the song, the seek bar and the
    /// volume) while the visualizer draws behind them, so they read over it.
    /// On by default.
    pub player_bar_boxes: bool,
    /// Beside the cover in a computer's player bar, where the song plays
    /// from, over the title, and its album, under it (round 181). A short
    /// bar moves them beside the other lines, or leaves them out. On by
    /// default.
    pub player_bar_from: bool,
    pub player_bar_album: bool,
    /// The player bar's height in points, set by dragging its top edge.
    pub player_bar_height: f32,
    /// Which end of the player bar the play buttons stand at.
    #[serde(deserialize_with = "lenient")]
    pub transport_side: TransportSide,
    /// Whether the volume triangle settles on tens of percent when clicked or
    /// dragged; Shift gives any percent either way.
    pub volume_snap: bool,
    /// Whether a box beside the volume shows its percent and takes a typed
    /// one.
    pub volume_box: bool,
    /// A computer's player bar as arranged (round 179): its parts in
    /// order, which show, and any dropped where they are. None is the
    /// default for `transport_side`. The percent box's own `shown` is kept
    /// true here: `volume_box` says whether it shows.
    #[serde(
        default,
        deserialize_with = "lenient_bar_layout",
        skip_serializing_if = "Option::is_none"
    )]
    pub player_bar_layout: Option<Vec<BarSlot>>,
    /// Whether a part dragged along the player bar lands in the nearest gap
    /// between the others; off, it stays where it is dropped. On by default.
    pub player_bar_snap: bool,
    /// Whether the player bar's accent, on its tiles, waveform and volume,
    /// is the playing cover's colour instead of the theme's.
    pub song_colours: bool,
    /// How many frames a second the player bar's visualizer and the mini
    /// player's analyser draw; 0 is uncapped. MilkDrop has its own.
    pub visualizer_fps: u32,
    /// Keep the visualizers and animations at their full rate while another
    /// window has focus, rather than halving it. Hidden, locked and
    /// display-off still stop them.
    pub full_rate_unfocused: bool,
    /// Ask first, saying about how many requests it takes, before a read
    /// that takes many requests to Spotify, such as Relations reading every
    /// playlist's songs.
    pub ask_before_heavy_reads: bool,
    /// Read the queue once in so many songs while the same playlist or album
    /// plays untouched, the rows moving by themselves in between.
    pub queue_refresh_spaced: bool,
    /// In how many; see [`queue_refresh_songs`].
    pub queue_refresh_songs: u32,
    /// Read the queue, library checks, song details and the playlist library
    /// over the playback session, under Spotify's own client ID, instead of
    /// with the listener's app, at all times. Off, and turned on only by the
    /// listener; see [`Settings::more_reads`].
    pub more_session_reads: bool,
    /// Read that way only what Spotify refuses the listener's app for its
    /// quota, until that hold ends. Off, and turned on only by the listener.
    /// Apart from `more_session_reads`, so an older version still reads the
    /// file.
    pub session_reads_when_refused: bool,
    /// How long unused copies of what came from Spotify are kept here.
    pub keep_level: KeepLevel,
    /// When that was first counted, in Unix seconds: no copy is older. Zero
    /// until the first start that knows of it.
    pub keep_since: i64,
    /// Unused copies go by themselves: agreed to by deleting them once, and
    /// asked again after another level is chosen.
    pub keep_delete_unused: bool,
    /// Playlists kept whole on disk: read to their end while nothing else
    /// is read, and again only for what changed.
    pub full_copies: Vec<String>,
    /// Keep more and Everything: a kept song's details show the date they
    /// were read. Off until the listener confirms it.
    pub keep_show_as_of: bool,
    /// Signing out asks whether to keep or clear the song details and likes
    /// kept for the account. Off, they are kept, as the playlists' songs are.
    pub keep_ask_on_sign_out: bool,
    /// Everything: kept likes are asked again only on Refresh, not after 30
    /// days. Off until the listener confirms it.
    pub keep_likes_on_refresh: bool,
    /// Last local volume, 0..=65535.
    pub volume: u16,
    /// Whether the library sidebar is visible.
    pub sidebar_visible: bool,
    /// The phone's panes left to right, by name; one left out is hidden.
    /// Empty for the default order with every pane.
    pub phone_panes: Vec<String>,
    /// Two neighbouring panes side by side on a screen wide enough for
    /// them, such as a tablet's or an unfolded phone's.
    pub phone_two_panes: bool,
    /// The playing album's art docked large at the sidebar's bottom.
    pub art_expanded: bool,
    /// Use compact single-line rows without cover art in the sidebar.
    pub sidebar_compact: bool,
    /// Show the Library as responsive cover cards instead of rows.
    pub sidebar_grid: bool,
    /// Show the Library as the playlist map in place of rows or cards.
    pub sidebar_map: bool,
    /// How pane 1 shows the Library, once chosen there; until then it
    /// shows it as pane 2 does ([`Self::sidebar_grid`], [`Self::sidebar_map`]).
    pub middle_library: Option<LibraryLook>,
    pub sidebar_width: f32,
    /// The sidebar's width while it shows the map, wider than the list's.
    pub sidebar_map_width: f32,
    /// The sidebar's width while it holds a page in place of the Library.
    pub sidebar_page_width: f32,
    /// Keep every play rather than the newest 500, moving older ones to
    /// files of their own.
    pub keep_every_play: bool,
    /// Plays of the same song in a row are one row in Recents, with a
    /// count. Only what is shown: the history keeps every play.
    pub fold_repeats: bool,
    /// Vacuum: names and pictures replaced by stand-ins, and what centres
    /// on people and popularity hidden. See [`crate::vacuum`].
    pub vacuum: VacuumSettings,
    pub lyrics_width: f32,
    pub queue_width: f32,
    /// The queue panel the other way up: the playing song on top of Queue
    /// with what comes next below it, under Recent's history, and in Both
    /// what played above it and what comes next below. Off, play runs down
    /// the panel: what comes next above the song, what played below.
    pub queue_flipped: bool,
    /// Use compact single-line rows without cover art in track lists.
    pub tracklist_compact: bool,
    /// A playlist scrolls on half a pane past its last song, so there is
    /// room to drop songs at its end.
    pub playlist_end_room: bool,
    /// Linux: middle-click a list to autoscroll it. Off by default, because
    /// Linux desktops usually paste the primary selection on middle click.
    /// Windows always autoscrolls and macOS never does.
    pub middle_click_autoscroll: bool,
    pub search_history: Vec<String>,
    pub show_shortcut_hints: bool,
    /// An optional personal Spotify Web API application id. The shared
    /// application remains active for coverage when this is present.
    pub web_client_id: Option<String>,
    /// Legacy reminder time, retained for older Spotifast versions.
    pub personal_app_nudge_at: Option<String>,
    /// The listener has dismissed or followed the personal-app introduction.
    pub personal_app_intro_seen: bool,
    /// When the "Spotify is being slow" banner last appeared and how often
    /// the listener closed it. Kept by the app, not chosen in Settings.
    pub slow_app_banner: SlowAppBanner,
    /// Local playback has been authorized at least once on this machine, so
    /// the app can resume it silently instead of prompting.
    pub playback_authorized: bool,
    /// Closing the window hides to the tray and keeps the music playing.
    pub keep_playing_in_background: bool,
    /// Linux and Windows: the tray icon in colour, white or black (#128).
    pub tray_icon: TrayIcon,
    /// Show the interactive Now Playing widget when hovering over the MacBook notch.
    pub mac_notch_widget: bool,
    /// macOS: keep Spotifast in the Dock and Cmd-Tab. Off makes it a
    /// menu-bar app, whose menu-bar icon is the way back (#837).
    pub mac_show_in_dock: bool,
    /// Ask GitHub once a day whether a newer release exists.
    pub check_for_updates: bool,
    /// A newer release on the same major version downloads in the
    /// background and installs at the next start (fastframe-update's
    /// `policy`). Replaces `download_updates_automatically`, which only
    /// downloaded and was off by default; that key is no longer read, so
    /// every copy starts with this on.
    pub update_automatically: bool,
    /// When an update downloaded on its own installs, with
    /// `update_automatically` on ([`Settings::update_when`]). Settings saved
    /// before it had none: they wait for a pause, and `update_automatically`
    /// off still reads as Off.
    #[serde(rename = "update_when")]
    pub update_moment: UpdateWhen,
    /// The newest version that ran on this computer, so a person who went
    /// back to an older one is not updated past it on its own.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub newest_run: Option<String>,
    /// Context URIs and the local Liked Songs key, in pin order.
    pub pinned_contexts: Vec<String>,
    /// Older settings keep Liked Songs first until it is moved or unpinned.
    pub liked_songs_pinned: bool,
    /// The sidebar's own playlist order, set by dragging rows. Kept while
    /// another sort is selected; empty means no saved local arrangement.
    pub sidebar_order: Vec<String>,
    /// Sirensong custom order, by account: the Library as the listener
    /// arranged it, in folders of their own at any depth
    /// (`crate::library_tree`). An account has none until that order is
    /// first shown, when it starts from Spotify's tree.
    pub library_trees: std::collections::BTreeMap<String, crate::library_tree::LibraryTree>,
    /// Colours of their own, chosen with Color… in a folder's or a
    /// playlist's menu, as `#RRGGBB`: a folder's under `folder:` and its
    /// id, a playlist's under its URI. Anything not here takes its colour
    /// from the map's rainbow, or from the folder it is in.
    pub item_colours: std::collections::BTreeMap<String, String>,
    /// The colours last chosen with Color…, the newest first, eight at
    /// most ([`remember_colour`]).
    pub recent_colours: Vec<String>,
    /// Palettes saved on the Colors page (round 173): each a whole
    /// coloring of the Library, a name and the colors of their own it gives,
    /// keyed as in [`Settings::item_colours`].
    pub colour_palettes: Vec<SavedPalette>,
    /// The number ([`SavedPalette::id`]) of the saved palette in use,
    /// which keeps the colors as they are when another is chosen; none
    /// after a built-in one.
    #[serde(deserialize_with = "palette_in_use")]
    pub colour_palette_in_use: Option<u64>,
    /// Keep playlists in the recycling bin until they are deleted from it
    /// (round 176). Off, each goes 90 days after it went in.
    pub recycle_bin_forever: bool,
    /// Keep Sirensong custom order in step with Spotify's: what Spotify's
    /// tree holds (playlists and folders) moves on both.
    pub library_sync: bool,
    /// When both orders changed apart: ask, take Spotify's, or keep this
    /// computer's.
    pub library_conflicts: LibraryConflicts,
    /// The results a new search opens on: all of them mixed, or one kind.
    pub search_default: crate::model::SearchFilter,
    /// Every search's results are kept on this computer, in the search log.
    pub search_log: bool,
    /// Home has a button that opens the search log.
    pub search_log_button: bool,
    /// The Queue, Lyrics and Friends panels may stand open side by side;
    /// off, opening one closes the others.
    pub stack_side_panels: bool,
    /// More pages may stand side by side in the middle, as many as fit at
    /// their narrowest with the Library's pane open.
    pub more_panes: bool,
    /// With `more_panes`, any number: those that do not fit scroll sideways.
    pub any_number_of_panes: bool,
    /// A click in the Library opens the page beside it: from the Library's
    /// pane in pane 1, from the Library in pane 1 in pane 2. Off, a click
    /// opens where it was made, as everywhere else.
    pub library_opens_beside: bool,
    /// Where each side panel stands ([`side_panel_places`] reads it).
    pub side_panels: Vec<PanelPlace>,
    /// Which optional items the menus show.
    pub menu_items: MenuItems,
    /// The Library opens inside [`Settings::start_folder`] when Sirensong
    /// starts, rather than at the top.
    pub start_in_folder: bool,
    /// The folder the Library opens in at launch, by its id, while
    /// [`Settings::start_in_folder`] is on; a folder gone since is ignored.
    pub start_folder: Option<String>,
    /// How large the lyrics' words are, as a share of their usual size:
    /// Ctrl and the wheel over them change it ([`lyrics_scale`]).
    pub lyrics_scale: f32,
    /// Ask LRCLIB for lyrics when Spotify has none for a song. On by
    /// default; off stops every request to it, a game's included.
    pub lyrics_from_lrclib: bool,
    /// The sung line fills with the accent word by word, as the words are
    /// sung: by their own times where the lyrics give them, or else spread
    /// over the line's. Off, the whole line lights at once. On by default.
    pub lyrics_word_fill: bool,
    /// Letting go of the seek bar's marker for a lyric line's time, in
    /// the lyrics editor, plays from a moment before the line's new time,
    /// to hear it: the song's position moves, a paused song stays paused
    /// (round 185). On by default.
    pub lyrics_play_from_moved: bool,
    /// Explicit order per Library shelf. Missing shelves keep their previous
    /// behaviour; selecting another order never deletes the local arrangement.
    pub library_sort: std::collections::BTreeMap<LibraryShelf, LibrarySort>,
    /// Show only playlists owned by the signed-in account in the playlist shelf.
    pub library_by_you: bool,
    /// On the Settings page, the top bar's search box searches the
    /// settings instead of Spotify.
    pub settings_search_in_topbar: bool,
    /// The order of a Library that lists more than one kind, shared by all
    /// of them; `None` is recently played.
    pub library_mixed_sort: Option<LibrarySort>,
    /// A Library of more than one kind keeps each kind together, the way
    /// the shelves list them, rather than mixing them in one list.
    pub library_group_kinds: bool,
    /// The kinds ticked in the Library's filters; none ticked lists them all.
    pub library_kinds: Vec<LibraryShelf>,
    /// Interface zoom, egui's zoom factor; Ctrl+plus/minus changes it.
    pub zoom: f32,
    /// The Winamp window is open.
    pub winamp_window: bool,
    /// Windows and X11: keep a taskbar button while the Winamp window is visible.
    pub winamp_show_taskbar: bool,
    /// The mini player opens beside the main window instead of in its place.
    pub mini_player_beside: bool,
    /// Windows and Linux: draw Spotifast's own title bar and window buttons
    /// instead of the desktop frame.
    pub custom_titlebar: bool,
    /// With Spotifast's own title bar, show Spotifast's version and this
    /// fork's in the top bar, where the borderless window has no title.
    pub show_version: bool,
    /// Show in the top bar how many requests were sent to Spotify this
    /// quarter hour, against how many were sent in the latest one in which
    /// Spotify refused one.
    pub request_counter: RequestCounter,
    /// Playlist changes Spotify has not confirmed show at once, dimmed until
    /// Spotify answers, and a refused one stays marked until retried or
    /// dismissed.
    pub show_pending_sync: bool,
    /// A song dimmed while it goes into or out of a playlist also shows a +
    /// or a − before its name.
    pub show_change_signs: bool,
    /// Show only what was asked for: none of Spotify's suggestions (Made
    /// for you, top mixes, new releases, recommendations, Fans also like),
    /// and no Autoplay. Nothing is asked of Spotify for them either.
    pub only_what_i_ask_for: bool,
    /// Skin file or folder name. `None` selects the built-in skin.
    pub skin: Option<String>,
    /// Pick a different skin each time the mini player opens; `skin` holds
    /// the one picked.
    pub random_skin: bool,
    /// Screen pixels per skin pixel; `None` picks double size for the
    /// display.
    pub skin_scale: Option<u8>,
    /// The Winamp window stays above other windows.
    pub winamp_on_top: bool,
    /// The mini player's visualiser: bars, scope, or off.
    pub vis: VisMode,
    /// The playlist window is open under the mini player.
    pub playlist_open: bool,
    /// How tall the playlist window is, in skin pixels.
    pub playlist_height: u32,
    /// The equalizer window is open under the mini player.
    pub eq_open: bool,
    /// The equalizer shapes local playback.
    pub eq_on: bool,
    /// The preamp, in decibels, never above zero.
    pub eq_preamp_db: f32,
    /// The ten bands, in decibels, 60 Hz to 16 kHz.
    pub eq_bands_db: [f32; 10],
    /// Equalizer presets saved here, listed after the built-in ones (#702).
    pub eq_user_presets: Vec<UserEqPreset>,
    /// The presets saved in Spotify's desktop app on this computer, as the
    /// last import found them, listed between the built-in ones and these.
    pub eq_spotify_presets: Vec<UserEqPreset>,
    /// The balance, -1 all left to 1 all right.
    pub balance: f32,
    /// Play both channels the same.
    pub mono: bool,
    /// The playlist window is rolled up to its title bar.
    pub playlist_shaded: bool,
    /// The equalizer window is rolled up to its title bar.
    pub eq_shaded: bool,
    /// The main window is rolled up to its title bar.
    pub winamp_shaded: bool,
    /// The MilkDrop window is open (its own window, not part of the skin).
    pub milkdrop_open: bool,
    /// How long each preset plays before the next, in seconds.
    pub milkdrop_seconds: u32,
    /// How many frames a second the MilkDrop window draws; 0 is uncapped.
    pub milkdrop_fps: u32,
    /// Last reported MilkDrop screen refresh rate. The first value sets the
    /// default frame rate; this field is not directly configurable.
    pub milkdrop_screen_hz: u32,
    /// The picture's inner resolution: 1 full, 2 half, 4 quarter.
    pub milkdrop_scale: u32,
    /// The MilkDrop window fills the screen.
    pub milkdrop_fullscreen: bool,
    /// The MilkDrop panel's height in the mini player, in skin pixels.
    pub milkdrop_panel_height: u32,
    /// MilkDrop rather than the cover's art behind full screen lyrics.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub lyrics_milkdrop: bool,
    /// The MilkDrop window's size in logical points, when not full-screen.
    pub milkdrop_size: [f32; 2],
    /// Which proxy to use. Older files without this field stay on `system`.
    #[serde(default, skip_serializing_if = "proxy_mode_is_system")]
    pub proxy_mode: ProxyMode,
    /// Combined address from older settings files. Split into host and port
    /// on load; not written again.
    #[serde(default, skip_serializing)]
    pub proxy: String,
    /// Host of a manual HTTP or SOCKS5 proxy. Ignored when the mode is Off
    /// or System.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub proxy_host: String,
    /// Port of a manual HTTP or SOCKS5 proxy.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub proxy_port: String,
    /// Optional proxy login for Web requests.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub proxy_username: String,
    /// Optional proxy password, in memory and the platform credential store.
    /// Legacy JSON copies remain until protected migration succeeds.
    #[serde(default, skip_serializing)]
    pub proxy_password: String,
    /// Legacy settings and their password must survive until protected migration
    /// succeeds. This flag is only in memory and is never persisted.
    #[serde(skip)]
    pub proxy_password_legacy: bool,
}

impl std::fmt::Debug for Settings {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // Serialization already omits the password and old combined URL.
        // Keep the proxy username out of diagnostics as well.
        let mut preferences = serde_json::to_value(self).map_err(|_| std::fmt::Error)?;
        if let Some(fields) = preferences.as_object_mut() {
            fields.remove("proxy_username");
        }
        f.debug_struct("Settings")
            .field("preferences", &preferences)
            .finish()
    }
}

impl Settings {
    /// Whether to play similar songs once the music ends: Autoplay, unless
    /// only what was asked for is to play.
    pub fn autoplay_on(&self) -> bool {
        self.autoplay && !self.only_what_i_ask_for
    }
}

impl Default for Settings {
    /// Supply the initial preferences and defaults for fields absent from older
    /// settings files, including an inactive playlist ownership filter.
    fn default() -> Self {
        Self {
            soloist_enabled: false,
            device_name: "Sirensong".to_string(),
            device_name_checked: false,
            bitrate: 320,
            normalisation: false,
            autoplay: true,
            gapless: true,
            shuffle_menu: false,
            shuffle_mode: ShuffleMode::Spotify,
            shuffle_rules: ShuffleRules::default(),
            audio_device: None,
            local_files_folder: None,
            local_files_folders: Vec::new(),
            local_files_added: false,
            audio_buffer_ms: default_buffer_ms(),
            audio_cache: true,
            audio_cache_mb: 1024,
            theme: ThemeChoice::System,
            language: LanguageChoice::System,
            custom_theme: None,
            custom_theme_cache: None,
            system_theme_cache: None,
            theme_pair: crate::theme::ThemePair::default(),
            home: HomeSettings::default(),
            accent_from_art: true,
            player_bar_vis: PlayerBarVis::Off,
            player_bar_vis_click: true,
            horizon_glow: true,
            idle_stage: false,
            vis_with_wave: VisWithWave::Fade,
            waveform_seek: true,
            waveform_seek_offered: false,
            waveform_rainbow: false,
            waveform_full_width: false,
            waveform_place: WaveformPlace::Center,
            player_bar_boxes: true,
            player_bar_from: true,
            player_bar_album: true,
            player_bar_height: PLAYER_BAR_HEIGHTS.0,
            transport_side: TransportSide::Left,
            volume_snap: true,
            volume_box: true,
            player_bar_layout: None,
            player_bar_snap: true,
            song_colours: false,
            visualizer_fps: crate::milkdrop::DEFAULT_FPS,
            full_rate_unfocused: true,
            ask_before_heavy_reads: true,
            queue_refresh_spaced: true,
            queue_refresh_songs: 5,
            more_session_reads: false,
            session_reads_when_refused: false,
            keep_level: KeepLevel::Standard,
            keep_since: 0,
            keep_delete_unused: false,
            full_copies: Vec::new(),
            keep_show_as_of: false,
            keep_ask_on_sign_out: false,
            keep_likes_on_refresh: false,
            volume: (u16::MAX as u32 * 70 / 100) as u16,
            sidebar_visible: true,
            phone_panes: Vec::new(),
            phone_two_panes: true,
            art_expanded: false,
            sidebar_compact: false,
            sidebar_grid: false,
            sidebar_map: false,
            middle_library: None,
            sidebar_width: 320.0,
            sidebar_map_width: 520.0,
            sidebar_page_width: 520.0,
            keep_every_play: false,
            fold_repeats: true,
            vacuum: VacuumSettings::default(),
            lyrics_width: 360.0,
            queue_width: 360.0,
            queue_flipped: false,
            tracklist_compact: false,
            playlist_end_room: true,
            middle_click_autoscroll: false,
            search_history: Vec::new(),
            show_shortcut_hints: true,
            web_client_id: None,
            personal_app_nudge_at: None,
            personal_app_intro_seen: false,
            slow_app_banner: SlowAppBanner::default(),
            playback_authorized: false,
            keep_playing_in_background: true,
            tray_icon: TrayIcon::Colour,
            mac_notch_widget: false,
            mac_show_in_dock: true,
            check_for_updates: true,
            update_automatically: true,
            update_moment: UpdateWhen::WhenPaused,
            newest_run: None,
            pinned_contexts: Vec::new(),
            liked_songs_pinned: true,
            sidebar_order: Vec::new(),
            library_trees: Default::default(),
            item_colours: std::collections::BTreeMap::new(),
            recent_colours: Vec::new(),
            colour_palettes: Vec::new(),
            colour_palette_in_use: None,
            recycle_bin_forever: true,
            library_sync: true,
            library_conflicts: LibraryConflicts::Ask,
            search_default: crate::model::SearchFilter::All,
            search_log: false,
            search_log_button: false,
            stack_side_panels: true,
            more_panes: false,
            library_opens_beside: false,
            any_number_of_panes: false,
            lyrics_scale: 1.0,
            lyrics_from_lrclib: true,
            lyrics_word_fill: true,
            lyrics_play_from_moved: true,
            menu_items: MenuItems::default(),
            start_in_folder: false,
            start_folder: None,
            side_panels: side_panel_places(&[]),
            library_sort: std::collections::BTreeMap::new(),
            library_by_you: false,
            settings_search_in_topbar: true,
            library_mixed_sort: None,
            library_group_kinds: true,
            library_kinds: vec![LibraryShelf::Playlists],
            zoom: 1.0,
            winamp_window: false,
            winamp_show_taskbar: true,
            mini_player_beside: false,
            custom_titlebar: false,
            show_version: false,
            request_counter: RequestCounter::Off,
            show_pending_sync: true,
            show_change_signs: false,
            only_what_i_ask_for: false,
            // New installs open the mini player in our own wide skin; a file
            // that says null keeps the classic one it chose.
            skin: Some(crate::skin::WIDE.into()),
            random_skin: false,
            skin_scale: None,
            winamp_on_top: false,
            vis: VisMode::default(),
            playlist_open: false,
            playlist_height: 174,
            eq_open: false,
            eq_on: false,
            eq_preamp_db: 0.0,
            eq_bands_db: [0.0; 10],
            eq_user_presets: Vec::new(),
            eq_spotify_presets: Vec::new(),
            balance: 0.0,
            mono: false,
            playlist_shaded: false,
            eq_shaded: false,
            winamp_shaded: false,
            milkdrop_open: false,
            milkdrop_seconds: crate::milkdrop::DEFAULT_SECONDS,
            milkdrop_fps: crate::milkdrop::DEFAULT_FPS,
            milkdrop_screen_hz: 0,
            milkdrop_scale: 1,
            milkdrop_fullscreen: false,
            milkdrop_panel_height: 232,
            lyrics_milkdrop: false,
            milkdrop_size: crate::milkdrop::DEFAULT_SIZE,
            proxy_mode: ProxyMode::System,
            proxy: String::new(),
            proxy_host: String::new(),
            proxy_port: String::new(),
            proxy_username: String::new(),
            proxy_password: String::new(),
            proxy_password_legacy: false,
        }
    }
}

fn default_buffer_ms() -> u32 {
    crate::sink::DEFAULT_BUFFER_MS
}

impl Settings {
    /// The local files folder, when one is set.
    pub fn local_files_folder(&self) -> Option<std::path::PathBuf> {
        self.local_files_folder
            .as_deref()
            .filter(|folder| !folder.trim().is_empty())
            .map(std::path::PathBuf::from)
    }

    /// The folders local files play from, in the order added. Settings from
    /// before several folders keep their one.
    pub fn local_files_folders(&self) -> Vec<std::path::PathBuf> {
        if self.local_files_folders.is_empty() {
            return self.local_files_folder().into_iter().collect();
        }
        self.local_files_folders
            .iter()
            .filter(|folder| !folder.trim().is_empty())
            .map(std::path::PathBuf::from)
            .collect()
    }

    /// Keeps `folders`, the first also where a version that knows only one
    /// folder looks.
    pub fn set_local_files_folders(&mut self, folders: &[std::path::PathBuf]) {
        self.local_files_folders = folders
            .iter()
            .map(|folder| folder.to_string_lossy().into_owned())
            .collect();
        self.local_files_folder = self.local_files_folders.first().cloned();
    }

    /// The one palette shown whatever the system's appearance: a chosen
    /// palette file, or Omarchy's while Follow system follows it.
    pub(crate) fn fixed_palette(&self) -> Option<crate::theme::Palette> {
        let theme = if self.custom_theme.is_some() {
            self.custom_theme_cache.as_ref()
        } else if self.theme == ThemeChoice::System {
            self.system_theme_cache.as_ref()
        } else {
            None
        };
        theme.map(|theme| theme.palette)
    }

    /// The palette to show while the system is `dark` or light: the fixed
    /// one, else Follow system's choice for that appearance. `None` leaves
    /// Spotifast's own Light or Dark.
    pub(crate) fn cached_palette(&self, dark: bool) -> Option<crate::theme::Palette> {
        if let Some(palette) = self.fixed_palette() {
            return Some(palette);
        }
        let base = fastframe_theme::Base::from_dark(dark);
        (self.theme == ThemeChoice::System && self.theme_pair.slot(base).is_some())
            .then(|| self.theme_pair.palette(base))
    }

    pub(crate) fn proxy_password_record(
        &self,
    ) -> Result<Option<crate::credentials::ProxyPassword>, String> {
        if self.proxy_password.is_empty() {
            return Ok(None);
        }
        let manual = ManualProxy::parse(
            ManualKind::Http,
            &self.proxy_host,
            &self.proxy_port,
            &self.proxy_username,
            &self.proxy_password,
        )?;
        Ok(manual.password_record())
    }

    pub(crate) fn restore_proxy_password(
        &mut self,
        saved: &crate::credentials::ProxyPassword,
    ) -> bool {
        let Ok(mut manual) = ManualProxy::parse(
            ManualKind::Http,
            &self.proxy_host,
            &self.proxy_port,
            &self.proxy_username,
            "",
        ) else {
            return false;
        };
        if !manual.restore_password(saved) {
            return false;
        }
        self.proxy_password = manual.password;
        true
    }

    pub fn proxy_preferences(&self) -> ProxyPreferences {
        ProxyPreferences {
            mode: self.proxy_mode,
            host: self.proxy_host.clone(),
            port: self.proxy_port.clone(),
            username: self.proxy_username.clone(),
        }
    }

    pub fn library_pins(&self) -> Vec<String> {
        let mut pins = self.pinned_contexts.clone();
        if !self.liked_songs_pinned {
            pins.retain(|key| key != LIKED_SONGS_KEY);
        } else if !pins.iter().any(|key| key == LIKED_SONGS_KEY) {
            pins.insert(0, LIKED_SONGS_KEY.into());
        }
        pins
    }

    pub fn load(path: &Path) -> Self {
        match std::fs::read_to_string(path) {
            Ok(text) => {
                // A file edited in Notepad or Windows PowerShell can start with
                // a byte order mark, which JSON does not allow.
                let text = text.strip_prefix('\u{feff}').unwrap_or(&text);
                let mut settings = serde_json::from_str(text).unwrap_or_else(|error| {
                    log::warn!("settings at {} are unreadable: {error}", path.display());
                    Self::default()
                });
                settings.migrate_proxy(text);
                settings.forget_unusable_screen_rate();
                settings.leave_spotifasts_device_name();
                settings.offer_the_waveform_seek_bar();
                settings.number_palettes();
                settings.proxy_password_legacy = !settings.proxy_password.is_empty();
                settings
            }
            // With no file there is no name of Spotifast's to leave.
            Err(_) => Self {
                device_name_checked: true,
                waveform_seek_offered: true,
                ..Self::default()
            },
        }
    }

    /// Once, a device name that is or ends in Spotifast's becomes
    /// Sirensong's: "Desk Spotifast" reads "Desk Sirensong".
    fn leave_spotifasts_device_name(&mut self) {
        if std::mem::replace(&mut self.device_name_checked, true) {
            return;
        }
        if let Some(own) = self.device_name.trim_end().strip_suffix("Spotifast")
            && (own.is_empty() || own.ends_with(' '))
        {
            self.device_name = format!("{own}Sirensong");
        }
    }

    /// Gives each saved palette a number of its own where it has none or
    /// shares one, and leaves none in use if the one in use is gone.
    pub fn number_palettes(&mut self) {
        let mut seen = std::collections::HashSet::new();
        let mut next = self.new_palette_id();
        for palette in &mut self.colour_palettes {
            if palette.id == 0 || !seen.insert(palette.id) {
                palette.id = next;
                seen.insert(next);
                next += 1;
            }
        }
        if self
            .colour_palette_in_use
            .is_some_and(|id| !self.colour_palettes.iter().any(|palette| palette.id == id))
        {
            self.colour_palette_in_use = None;
        }
    }

    /// A number no saved palette has.
    pub fn new_palette_id(&self) -> u64 {
        self.colour_palettes
            .iter()
            .map(|palette| palette.id)
            .max()
            .unwrap_or(0)
            + 1
    }

    /// The saved palette numbered `id`.
    pub fn palette(&self, id: u64) -> Option<&SavedPalette> {
        self.colour_palettes.iter().find(|palette| palette.id == id)
    }

    /// Once, the waveform seek bar comes on for settings saved before it
    /// was on by default; turned off since, it stays off.
    fn offer_the_waveform_seek_bar(&mut self) {
        if !std::mem::replace(&mut self.waveform_seek_offered, true) {
            self.waveform_seek = true;
        }
    }

    /// What **Read more through the player's connection** is set to.
    pub fn more_reads(&self) -> MoreSessionReads {
        if self.more_session_reads {
            MoreSessionReads::Always
        } else if self.session_reads_when_refused {
            MoreSessionReads::WhenRefused
        } else {
            MoreSessionReads::Off
        }
    }

    /// Only its own control in Settings calls this; a test reads the source
    /// for that.
    pub fn set_more_reads(&mut self, choice: MoreSessionReads) {
        self.more_session_reads = choice == MoreSessionReads::Always;
        self.session_reads_when_refused = choice == MoreSessionReads::WhenRefused;
    }

    /// What **Install updates** is set to: Off whenever
    /// `update_automatically` is off.
    pub fn update_when(&self) -> UpdateWhen {
        match self.update_moment {
            _ if !self.update_automatically => UpdateWhen::Off,
            UpdateWhen::Off => UpdateWhen::WhenPaused,
            moment => moment,
        }
    }

    /// Sets **Install updates**. Off turns `update_automatically` off and
    /// keeps the moment chosen before, for turning it back on.
    pub fn set_update_when(&mut self, choice: UpdateWhen) {
        self.update_automatically = choice != UpdateWhen::Off;
        if choice != UpdateWhen::Off {
            self.update_moment = choice;
        }
    }

    /// The settings as their file holds them.
    pub fn encode(&self) -> Option<String> {
        serde_json::to_string_pretty(self)
            .map_err(|error| log::warn!("unable to encode settings: {error}"))
            .ok()
    }

    /// Writes the settings and waits for the disk. The app saves through
    /// its [`fastframe_file::Writer`] instead.
    pub fn save(&self, path: &Path) {
        let Some(text) = self.encode() else { return };
        if let Err(error) = fastframe_file::write(path, text) {
            log::warn!("unable to save settings to {}: {error}", path.display());
        }
    }

    pub fn remember_search(&mut self, query: &str) {
        let query = query.trim();
        if query.is_empty() {
            return;
        }
        self.search_history.retain(|entry| entry != query);
        self.search_history.insert(0, query.to_string());
        self.search_history.truncate(12);
    }

    /// Forgets the frame rate an earlier version set from Windows's 1 Hz
    /// "hardware default", taken then as MilkDrop's first screen rate, and
    /// that screen rate with it, so MilkDrop's next real report is learned
    /// as the first. A frame rate chosen since, or learned from a real
    /// screen before, stays, and so does the 1 Hz beside it, which no dial
    /// shows and the next real report replaces.
    pub(crate) fn forget_unusable_screen_rate(&mut self) {
        let hz = self.milkdrop_screen_hz;
        if hz == 0 || crate::milkdrop::is_screen_rate(hz) || self.milkdrop_fps != hz {
            return;
        }
        self.milkdrop_fps = crate::milkdrop::DEFAULT_FPS;
        self.milkdrop_screen_hz = 0;
    }

    pub(crate) fn migrate_proxy(&mut self, text: &str) {
        if !text.contains("\"proxy_mode\"") {
            self.proxy_mode = infer_legacy_proxy_mode(&self.proxy);
        }
        if self.proxy_host.is_empty() && !self.proxy.trim().is_empty() {
            let (host, port) = split_legacy_address(&self.proxy);
            self.proxy_host = host;
            if self.proxy_port.is_empty() {
                self.proxy_port = port;
            }
        }
    }

    /// The proxy the HTTP client should use. Off and System always succeed.
    /// HTTP and SOCKS5 need a host and port.
    pub fn proxy_config(&self) -> Result<ProxyConfig, String> {
        match self.proxy_mode {
            ProxyMode::Off => Ok(ProxyConfig::Off),
            ProxyMode::System => Ok(ProxyConfig::System),
            ProxyMode::Http => Ok(ProxyConfig::Http(ManualProxy::parse(
                ManualKind::Http,
                &self.proxy_host,
                &self.proxy_port,
                &self.proxy_username,
                &self.proxy_password,
            )?)),
            ProxyMode::Socks => Ok(ProxyConfig::Socks(ManualProxy::parse(
                ManualKind::Socks,
                &self.proxy_host,
                &self.proxy_port,
                &self.proxy_username,
                &self.proxy_password,
            )?)),
        }
    }
}

fn infer_legacy_proxy_mode(proxy: &str) -> ProxyMode {
    let raw = proxy.trim();
    if raw.is_empty() {
        return ProxyMode::System;
    }
    let scheme = raw.split("://").next().unwrap_or("").to_ascii_lowercase();
    match scheme.as_str() {
        "socks" | "socks5" | "socks5h" => ProxyMode::Socks,
        _ => ProxyMode::Http,
    }
}

fn validate_host(host: &str) -> Result<String, String> {
    let host = host.trim();
    if host.is_empty() {
        return Err("enter a host".into());
    }
    let host = host
        .split_once("://")
        .map_or(host, |(_, rest)| rest)
        .trim_start_matches('[')
        .trim_end_matches(']');
    if host.is_empty() {
        return Err("enter a host".into());
    }
    if host.parse::<std::net::IpAddr>().is_ok() {
        return Ok(host.to_string());
    }
    if is_hostname(host) {
        return Ok(host.to_string());
    }
    Err("the host must be a hostname or IP address".into())
}

fn is_hostname(host: &str) -> bool {
    if host.len() > 253 || host.starts_with('.') || host.ends_with('.') {
        return false;
    }
    host.split('.').all(|label| {
        (1..=63).contains(&label.len())
            && !label.starts_with('-')
            && !label.ends_with('-')
            && label
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
    })
}

fn validate_port(port: &str) -> Result<u16, String> {
    let port = port.trim();
    if port.is_empty() {
        return Err("enter a port".into());
    }
    if !port.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err("the port must be a number between 1 and 65535".into());
    }
    match port.parse::<u16>() {
        Ok(port) if port > 0 => Ok(port),
        _ => Err("the port must be a number between 1 and 65535".into()),
    }
}

fn split_legacy_address(raw: &str) -> (String, String) {
    let raw = raw.trim();
    let rest = raw.split_once("://").map_or(raw, |(_, rest)| rest);
    let rest = rest.rsplit_once('@').map_or(rest, |(_, rest)| rest);
    if let Some(inner) = rest.strip_prefix('[')
        && let Some((host, port)) = inner.split_once("]:")
    {
        return (host.to_string(), port.trim().to_string());
    }
    if let Some((host, port)) = rest.rsplit_once(':')
        && !host.contains(':')
    {
        return (host.to_string(), port.trim().to_string());
    }
    (rest.to_string(), String::new())
}

/// The resolved proxy policy used by the HTTP client and local playback.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum ProxyConfig {
    /// Invalid saved settings block requests until corrected in the interface.
    Invalid(String),
    Off,
    #[default]
    System,
    Http(ManualProxy),
    Socks(ManualProxy),
}

impl ProxyConfig {
    pub(crate) fn password_record(&self) -> Option<crate::credentials::ProxyPassword> {
        match self {
            Self::Http(manual) | Self::Socks(manual) => manual.password_record(),
            _ => None,
        }
    }

    pub(crate) fn restore_password(&mut self, saved: &crate::credentials::ProxyPassword) -> bool {
        match self {
            Self::Http(manual) | Self::Socks(manual) => manual.restore_password(saved),
            _ => false,
        }
    }

    /// Librespot's CONNECT client only understands unauthenticated,
    /// plaintext HTTP proxies. Never give it a credential-bearing URL: the
    /// upstream client logs that URL at info level and does not send proxy
    /// authentication in either of its HTTP paths.
    pub fn librespot_url(&self) -> Option<reqwest::Url> {
        match self {
            Self::Http(manual) => manual.librespot_url(),
            Self::System => system_http_proxy(),
            Self::Invalid(_) | Self::Off | Self::Socks(_) => None,
        }
    }
}

/// The HTTP proxy System mode would hand librespot, if it can resolve one.
/// SOCKS system proxies are ignored: the engine cannot use them.
fn system_http_proxy() -> Option<reqwest::Url> {
    let matcher = hyper_util::client::proxy::matcher::Matcher::from_system();
    let dest = http::Uri::from_static("https://apresolve.spotify.com");
    let intercept = matcher.intercept(&dest)?;
    librespot_system_proxy(&intercept)
}

fn librespot_system_proxy(
    intercept: &hyper_util::client::proxy::matcher::Intercept,
) -> Option<reqwest::Url> {
    if intercept.basic_auth().is_some() || intercept.raw_auth().is_some() {
        return None;
    }
    http_proxy_from_uri(intercept.uri())
}

fn http_proxy_from_uri(uri: &http::Uri) -> Option<reqwest::Url> {
    match uri.scheme_str() {
        Some("http") => reqwest::Url::parse(&uri.to_string()).ok(),
        _ => None,
    }
}

#[derive(Clone, Copy)]
enum ManualKind {
    Http,
    Socks,
}

/// A configured HTTP or SOCKS5 endpoint.
#[derive(Clone, PartialEq, Eq)]
pub struct ManualProxy {
    endpoint: reqwest::Url,
    username: String,
    password: String,
}

impl std::fmt::Debug for ManualProxy {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ManualProxy")
            .field("url", &self.redacted())
            .finish()
    }
}

impl ManualProxy {
    fn password_record(&self) -> Option<crate::credentials::ProxyPassword> {
        if self.password.is_empty() {
            return None;
        }
        Some(crate::credentials::ProxyPassword {
            host: self.endpoint.host_str()?.to_string(),
            port: self.endpoint.port()?,
            username: self.username.clone(),
            password: self.password.clone(),
        })
    }

    fn restore_password(&mut self, saved: &crate::credentials::ProxyPassword) -> bool {
        if self.endpoint.host_str() != Some(saved.host.as_str())
            || self.endpoint.port() != Some(saved.port)
            || self.username != saved.username
        {
            return false;
        }
        self.password.clone_from(&saved.password);
        true
    }

    fn parse(
        kind: ManualKind,
        host: &str,
        port: &str,
        username: &str,
        password: &str,
    ) -> Result<Self, String> {
        let host = validate_host(host)?;
        let port = validate_port(port)?;
        let host = if host.contains(':') {
            format!("[{host}]")
        } else {
            host
        };
        let scheme = match kind {
            ManualKind::Http => "http",
            // Resolve Spotify hostnames at the proxy, so SOCKS mode does not
            // leak DNS queries or fail behind a proxy-only network.
            ManualKind::Socks => "socks5h",
        };
        let endpoint = reqwest::Url::parse(&format!("{scheme}://{host}:{port}"))
            .map_err(|error| format!("not a proxy address: {error}"))?;
        Ok(Self {
            endpoint,
            username: username.to_string(),
            password: password.to_string(),
        })
    }

    /// A reqwest proxy with credentials applied separately so build errors
    /// cannot echo a password.
    pub fn reqwest_proxy(&self) -> Result<reqwest::Proxy, reqwest::Error> {
        let mut proxy = reqwest::Proxy::all(self.endpoint.clone())?;
        if !self.username.is_empty() || !self.password.is_empty() {
            proxy = proxy.basic_auth(&self.username, &self.password);
        }
        Ok(proxy)
    }

    fn librespot_url(&self) -> Option<reqwest::Url> {
        (self.username.is_empty() && self.password.is_empty()).then(|| self.endpoint.clone())
    }

    /// The credential-free endpoint, for logs and the debugger.
    pub fn redacted(&self) -> reqwest::Url {
        self.endpoint.clone()
    }
}

#[cfg(test)]
mod tests {
    use super::{RECENT_COLOURS, Settings, remember_colour};

    /// Spotifast's name goes from the device name on the first load only.
    #[test]
    fn a_device_name_leaves_spotifast_once() {
        let path = std::env::temp_dir().join(format!(
            "sirensong-device-name-test-{}.json",
            std::process::id()
        ));
        let load = |text: &str| {
            std::fs::write(&path, text).unwrap();
            Settings::load(&path)
        };
        for (saved, shown) in [
            ("Desk Spotifast", "Desk Sirensong"),
            ("Spotifast", "Sirensong"),
            ("Desk", "Desk"),
            ("NotSpotifast", "NotSpotifast"),
        ] {
            let settings = load(&format!("{{\"device_name\":\"{saved}\"}}"));
            assert_eq!(settings.device_name, shown);
            assert!(settings.device_name_checked);
        }
        let typed = load("{\"device_name\":\"Desk Spotifast\",\"device_name_checked\":true}");
        assert_eq!(typed.device_name, "Desk Spotifast");
        std::fs::remove_file(&path).unwrap();
        assert!(Settings::load(&path).device_name_checked, "a fresh start");
    }

    /// Settings saved with the waveform seek bar off get it on once; a
    /// person who turns it off after that keeps it off.
    #[test]
    fn the_waveform_seek_bar_comes_on_once() {
        let path = std::env::temp_dir().join(format!(
            "sirensong-waveform-seek-test-{}.json",
            std::process::id()
        ));
        let load = |text: &str| {
            std::fs::write(&path, text).unwrap();
            Settings::load(&path)
        };
        let earlier = load("{\"waveform_seek\":false}");
        assert!(earlier.waveform_seek && earlier.waveform_seek_offered);
        let turned_off = load("{\"waveform_seek\":false,\"waveform_seek_offered\":true}");
        assert!(!turned_off.waveform_seek);
        let saved = serde_json::to_string(&turned_off).unwrap();
        assert!(!load(&saved).waveform_seek, "off stays off across saves");
        std::fs::remove_file(&path).unwrap();
        let fresh = Settings::load(&path);
        assert!(
            fresh.waveform_seek && fresh.waveform_seek_offered,
            "a fresh start"
        );
    }

    /// Settings saved before Install updates wait for a pause, or stay off
    /// when Update automatically was off; Off keeps the moment chosen
    /// before, for turning it back on.
    #[test]
    fn install_updates_follows_the_earlier_switch() {
        use super::UpdateWhen;
        let read = |text: &str| serde_json::from_str::<Settings>(text).unwrap();
        assert_eq!(read("{}").update_when(), UpdateWhen::WhenPaused);
        assert_eq!(
            read("{\"update_automatically\":false}").update_when(),
            UpdateWhen::Off
        );
        let mut settings = read("{\"update_when\":\"between_songs\"}");
        assert_eq!(settings.update_when(), UpdateWhen::BetweenSongs);
        settings.set_update_when(UpdateWhen::Off);
        assert!(!settings.update_automatically);
        let saved = read(&serde_json::to_string(&settings).unwrap());
        assert_eq!(saved.update_when(), UpdateWhen::Off);
        settings.set_update_when(UpdateWhen::RightAway);
        assert!(settings.update_automatically);
        assert_eq!(settings.update_when(), UpdateWhen::RightAway);
        let text = serde_json::to_string(&settings).unwrap();
        assert!(text.contains("\"update_when\":\"right_away\""), "{text}");
    }

    #[test]
    fn new_profiles_follow_the_system_and_saved_choices_are_preserved() {
        use super::ThemeChoice;
        assert_eq!(Settings::default().theme, ThemeChoice::System);
        assert_eq!(ThemeChoice::default(), ThemeChoice::System);
        let empty: Settings = serde_json::from_str("{}").unwrap();
        assert_eq!(empty.theme, ThemeChoice::System);
        for (json, choice) in [("dark", ThemeChoice::Dark), ("light", ThemeChoice::Light)] {
            let settings: Settings =
                serde_json::from_value(serde_json::json!({"theme": json, "volume": 37})).unwrap();
            assert_eq!(settings.theme, choice);
            assert_eq!(settings.volume, 37);
        }
        let settings: Settings = serde_json::from_value(serde_json::json!({
            "theme": "dark", "system_theme_cache": {"broken": true}, "volume": 37
        }))
        .unwrap();
        assert!(settings.system_theme_cache.is_none());
        assert_eq!(settings.theme, ThemeChoice::Dark);
        assert_eq!(settings.volume, 37);
    }

    /// Files from before fastframe-audio was the only output name a
    /// librespot backend. It is read and ignored, the rest of the file still
    /// loads, and the key is not written back, which older builds read as
    /// their own default.
    #[test]
    fn an_old_audio_backend_is_read_and_ignored() {
        for backend in ["pulseaudio", "rodio", "alsa", "no-such-backend"] {
            let settings: Settings = serde_json::from_value(serde_json::json!({
                "audio_backend": backend,
                "audio_device": "PipeWire Sound Server",
                "volume": 37,
            }))
            .unwrap();
            assert_eq!(settings.volume, 37);
            assert_eq!(
                settings.audio_device.as_deref(),
                Some("PipeWire Sound Server")
            );
            let saved: serde_json::Value =
                serde_json::from_str(&settings.encode().unwrap()).unwrap();
            assert!(saved.get("audio_backend").is_none());
            assert_eq!(saved["audio_device"], "PipeWire Sound Server");
        }
    }

    #[test]
    fn language_follows_the_system_unless_a_known_locale_was_chosen() {
        use super::LanguageChoice;
        use crate::i18n::Locale;
        assert_eq!(Settings::default().language, LanguageChoice::System);
        let older: Settings = serde_json::from_value(serde_json::json!({"volume": 37})).unwrap();
        assert_eq!(older.language, LanguageChoice::System);
        assert_eq!(older.volume, 37);
        for (json, choice) in [
            (serde_json::json!("system"), LanguageChoice::System),
            (
                serde_json::json!("es"),
                LanguageChoice::Locale(Locale::Spanish),
            ),
            (
                serde_json::json!("pt-BR"),
                LanguageChoice::Locale(Locale::PortugueseBrazil),
            ),
            (
                serde_json::json!("zh-Hant"),
                LanguageChoice::Locale(Locale::ChineseTraditional),
            ),
            (
                serde_json::json!("de"),
                LanguageChoice::Locale(Locale::German),
            ),
            // A language a later version added, or a hand-edited typo, keeps
            // the rest of the file and follows the system.
            (serde_json::json!("tlh"), LanguageChoice::System),
            (serde_json::json!(7), LanguageChoice::System),
            (serde_json::Value::Null, LanguageChoice::System),
        ] {
            let settings: Settings =
                serde_json::from_value(serde_json::json!({"language": json, "volume": 37}))
                    .unwrap();
            assert_eq!(settings.language, choice, "{json}");
            assert_eq!(settings.volume, 37);
        }
        for &locale in crate::i18n::LOCALES {
            let settings = Settings {
                language: LanguageChoice::Locale(locale),
                ..Default::default()
            };
            let text = serde_json::to_string(&settings).unwrap();
            assert!(text.contains(&format!("\"language\":\"{}\"", locale.tag())));
            let saved: Settings = serde_json::from_str(&text).unwrap();
            assert_eq!(saved.language, settings.language);
        }
        let text = serde_json::to_string(&Settings::default()).unwrap();
        assert!(text.contains("\"language\":\"system\""));
        assert_eq!(
            LanguageChoice::System.resolve(),
            Locale::English,
            "tests pin English"
        );
    }

    #[test]
    fn queue_width_round_trips_through_saved_settings() {
        let settings = Settings {
            queue_width: 300.0,
            ..Default::default()
        };
        let text = serde_json::to_string(&settings).unwrap();
        let restored: Settings = serde_json::from_str(&text).unwrap();
        assert_eq!(restored.queue_width, 300.0);
    }

    /// Older files keep the Dock icon; hiding it survives a save (#837).
    #[test]
    fn the_dock_icon_stays_unless_hidden_and_round_trips() {
        let empty: Settings = serde_json::from_str("{}").unwrap();
        assert!(empty.mac_show_in_dock);
        let hidden: Settings = serde_json::from_str(r#"{"mac_show_in_dock": false}"#).unwrap();
        assert!(!hidden.mac_show_in_dock);
        let encoded = serde_json::to_string(&hidden).unwrap();
        let decoded: Settings = serde_json::from_str(&encoded).unwrap();
        assert!(!decoded.mac_show_in_dock);
    }

    #[test]
    fn odd_shuffle_values_keep_their_defaults_and_the_other_settings() {
        use super::{ShuffleFavour, ShuffleMode, ShuffleRules};
        let read: Settings = serde_json::from_str(
            r#"{"gapless": false, "shuffle_menu": "yes", "shuffle_mode": "sideways",
                "shuffle_rules": {"favour": "loud", "hold_back": 300, "spread_albums": true}}"#,
        )
        .expect("one odd value does not fail the file");
        assert!(!read.gapless, "the other settings stay");
        assert!(!read.shuffle_menu);
        assert_eq!(read.shuffle_mode, ShuffleMode::Spotify);
        assert_eq!(read.shuffle_rules.favour, ShuffleFavour::None);
        assert_eq!(
            read.shuffle_rules.hold_back,
            ShuffleRules::default().hold_back
        );
        assert!(
            read.shuffle_rules.spread_albums,
            "the rules it understood stay"
        );
        let odd: Settings = serde_json::from_str(r#"{"shuffle_rules": 7}"#).unwrap();
        assert_eq!(odd.shuffle_rules, ShuffleRules::default());
    }

    #[test]
    fn shuffle_settings_default_off_and_round_trip() {
        use super::{ShuffleFavour, ShuffleMode, ShuffleRules};
        let empty: Settings = serde_json::from_str("{}").unwrap();
        assert!(!empty.shuffle_menu);
        assert_eq!(empty.shuffle_mode, ShuffleMode::Spotify);
        assert_eq!(empty.shuffle_rules, ShuffleRules::default());
        // A file with only some of the rules keeps the rest at their defaults.
        let partial: Settings = serde_json::from_str(
            r#"{"shuffle_menu": true, "shuffle_mode": "custom", "shuffle_rules": {"favour": "rarely_played", "hold_back": 80}}"#,
        )
        .unwrap();
        assert!(partial.shuffle_menu);
        assert_eq!(partial.shuffle_mode, ShuffleMode::Custom);
        assert_eq!(partial.shuffle_rules.favour, ShuffleFavour::RarelyPlayed);
        assert_eq!(partial.shuffle_rules.hold_back, 80);
        assert!(partial.shuffle_rules.spread_artists);
        let encoded = serde_json::to_string(&partial).unwrap();
        let decoded: Settings = serde_json::from_str(&encoded).unwrap();
        assert!(decoded.shuffle_menu);
        assert_eq!(decoded.shuffle_mode, ShuffleMode::Custom);
        assert_eq!(decoded.shuffle_rules, partial.shuffle_rules);
        let even: Settings = serde_json::from_str(r#"{"shuffle_mode": "even"}"#).unwrap();
        assert_eq!(even.shuffle_mode, ShuffleMode::Even);
    }

    #[test]
    fn mac_notch_widget_defaults_to_false_when_absent_and_round_trips_true() {
        let empty: Settings = serde_json::from_str("{}").unwrap();
        assert!(!empty.mac_notch_widget);
        let enabled: Settings = serde_json::from_str(r#"{"mac_notch_widget": true}"#).unwrap();
        assert!(enabled.mac_notch_widget);
        let encoded = serde_json::to_string(&enabled).unwrap();
        let decoded: Settings = serde_json::from_str(&encoded).unwrap();
        assert!(decoded.mac_notch_widget);
    }

    #[test]
    fn custom_theme_cache_round_trips_and_a_bad_cache_keeps_other_settings() {
        let mut settings: Settings = serde_json::from_str("{}").unwrap();
        assert!(settings.custom_theme.is_none() && settings.custom_theme_cache.is_none());
        settings.custom_theme = Some("gruvbox.json".into());
        let mut palette = crate::theme::Palette::light();
        palette.shadow = egui::Color32::from_rgba_unmultiplied(37, 128, 249, 117);
        settings.custom_theme_cache = Some(crate::theme::CustomTheme {
            filename: "gruvbox.json".into(),
            palette,
        });
        let encoded = serde_json::to_string(&settings).unwrap();
        assert_eq!(
            serde_json::from_str::<Settings>(&encoded).unwrap(),
            settings
        );
        let mut damaged = serde_json::to_value(&settings).unwrap();
        damaged["custom_theme_cache"] = serde_json::json!({"palette": "broken"});
        damaged["audio_cache_mb"] = 777.into();
        let recovered: Settings = serde_json::from_value(damaged).unwrap();
        assert_eq!(recovered.custom_theme.as_deref(), Some("gruvbox.json"));
        assert_eq!(recovered.audio_cache_mb, 777);
        assert!(recovered.custom_theme_cache.is_none());
    }

    /// Settings from before the light and dark pair keep their look, and
    /// write no pair until one is chosen (#619).
    #[test]
    fn follow_system_pairs_load_old_settings_unchanged_and_round_trip() {
        use super::ThemeChoice;
        use crate::theme::{CustomTheme, Palette};
        use fastframe_theme::Base;
        let mut nord = Palette::dark();
        nord.accent = egui::Color32::from_rgb(0x88, 0xc0, 0xd0);
        let cache = serde_json::to_value(CustomTheme {
            filename: "Nord.json".into(),
            palette: nord,
        })
        .unwrap();
        // One custom palette, with Follow system underneath: still Nord in
        // light and dark mode alike.
        let single: Settings = serde_json::from_value(serde_json::json!({
            "theme": "system", "custom_theme": "Nord.json", "custom_theme_cache": cache,
        }))
        .unwrap();
        assert!(single.theme_pair.is_default());
        assert_eq!(single.cached_palette(false), Some(nord));
        assert_eq!(single.cached_palette(true), Some(nord));
        // Plain Follow system: Spotifast's own Light and Dark.
        let follow: Settings = serde_json::from_str(r#"{"theme":"system"}"#).unwrap();
        assert_eq!(follow.cached_palette(false), None);
        assert_eq!(follow.cached_palette(true), None);
        let encoded = serde_json::to_value(&follow).unwrap();
        assert!(encoded.get("theme_pair").is_none(), "no pair, no field");

        let mut latte = Palette::light();
        latte.window = egui::Color32::from_rgb(0xef, 0xf1, 0xf5);
        let mut paired = follow.clone();
        assert!(paired.theme_pair.set(
            Base::Light,
            Some(&CustomTheme {
                filename: "Catppuccin Latte.json".into(),
                palette: latte,
            })
        ));
        assert_eq!(paired.cached_palette(false), Some(latte));
        assert_eq!(paired.cached_palette(true), None, "dark stays Spotifast's");
        let encoded = serde_json::to_string(&paired).unwrap();
        let decoded: Settings = serde_json::from_str(&encoded).unwrap();
        assert_eq!(decoded, paired);

        // A pair waits behind a fixed choice and comes back with Follow system.
        let mut fixed = paired.clone();
        fixed.theme = ThemeChoice::Dark;
        assert_eq!(fixed.cached_palette(false), None);
        fixed.theme = ThemeChoice::System;
        assert_eq!(fixed.cached_palette(false), Some(latte));

        // A damaged cache keeps the choice and the other settings.
        let mut damaged = serde_json::to_value(&paired).unwrap();
        damaged["theme_pair"]["light"]["palette"] = "broken".into();
        damaged["audio_cache_mb"] = 777.into();
        let recovered: Settings = serde_json::from_value(damaged).unwrap();
        assert_eq!(
            recovered.theme_pair.filename(Base::Light),
            Some("Catppuccin Latte.json")
        );
        assert_eq!(recovered.cached_palette(false), Some(Palette::light()));
        assert_eq!(recovered.audio_cache_mb, 777);
    }

    #[test]
    fn partial_home_preferences_keep_defaults_and_survive_a_settings_round_trip() {
        for (home, made_for_you, recommendations) in [
            ("{}", true, true),
            (r#"{"made_for_you":{"visible":false}}"#, false, true),
            (r#"{"recommendations":{"visible":false}}"#, true, false),
            (
                r#"{"made_for_you":{"visible":false},"recommendations":{"visible":false}}"#,
                false,
                false,
            ),
        ] {
            let settings: Settings =
                serde_json::from_str(&format!(r#"{{"volume":12345,"home":{home}}}"#)).unwrap();
            assert_eq!(settings.home.made_for_you.visible, made_for_you);
            assert_eq!(settings.home.recommendations.visible, recommendations);
            assert_eq!(settings.volume, 12345);
            let restored: Settings =
                serde_json::from_str(&serde_json::to_string(&settings).unwrap()).unwrap();
            assert_eq!(restored, settings);
        }
        let old: Settings = serde_json::from_str(r#"{"volume":12345}"#).unwrap();
        assert!(old.home.made_for_you.visible);
        assert!(old.home.recommendations.visible);
        assert_eq!(old.volume, 12345);
    }

    /// Notepad and Windows PowerShell can save UTF-8 with a byte order mark.
    /// A file edited that way, as the Home shelves guide asks, is still read
    /// rather than dropped as unreadable and replaced with the defaults.
    #[test]
    fn a_settings_file_saved_with_a_byte_order_mark_keeps_its_preferences() {
        let dir = std::env::temp_dir().join(format!("spotifast-bom-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let path = dir.join("settings.json");
        std::fs::write(
            &path,
            "\u{feff}{\"volume\":12345,\"home\":{\"made_for_you\":{\"visible\":false}}}",
        )
        .unwrap();
        let settings = Settings::load(&path);
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(settings.volume, 12345);
        assert!(!settings.home.made_for_you.visible);
    }

    /// Earlier versions kept Windows's 1 Hz "hardware default" as MilkDrop's
    /// screen rate and, the first time, as its frame rate. Loading forgets
    /// both, and leaves a frame rate chosen since, and a real rate, alone.
    #[test]
    fn a_saved_hardware_default_screen_rate_is_forgotten() {
        let dir =
            std::env::temp_dir().join(format!("spotifast-screen-default-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let path = dir.join("settings.json");
        let load = |text: &str| {
            std::fs::write(&path, text).unwrap();
            let settings = Settings::load(&path);
            (settings.milkdrop_screen_hz, settings.milkdrop_fps)
        };
        let learned = load(r#"{"milkdrop_screen_hz":1,"milkdrop_fps":1}"#);
        let chosen = load(r#"{"milkdrop_screen_hz":1,"milkdrop_fps":30}"#);
        let sixty = load(r#"{"milkdrop_screen_hz":1,"milkdrop_fps":60}"#);
        let real = load(r#"{"milkdrop_screen_hz":144,"milkdrop_fps":144}"#);
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(learned, (0, crate::milkdrop::DEFAULT_FPS));
        assert_eq!(chosen, (1, 30), "their rate stands");
        assert_eq!(
            sixty,
            (1, 60),
            "a chosen 60 is not taken for the default, which a real report would replace"
        );
        assert_eq!(real, (144, 144), "a real rate stays");
    }

    #[test]
    fn older_settings_keep_the_sidebar_visible() {
        let settings: Settings = serde_json::from_str("{}").unwrap();
        assert!(settings.sidebar_visible);
    }

    #[test]
    fn older_library_settings_keep_liked_songs_ahead_of_existing_pins() {
        let settings: Settings = serde_json::from_str(
            r#"{"pinned_contexts":["spotify:playlist:one"],"sidebar_order":["spotify:playlist:two"]}"#,
        ).unwrap();
        assert!(settings.liked_songs_pinned);
        assert_eq!(
            settings.library_pins(),
            [super::LIKED_SONGS_KEY, "spotify:playlist:one"]
        );
        assert_eq!(settings.sidebar_order, ["spotify:playlist:two"]);
    }

    /// The top bar searches the settings on their page unless turned off,
    /// in settings from before the choice too.
    #[test]
    fn the_top_bar_searches_settings_by_default() {
        assert!(Settings::default().settings_search_in_topbar);
        let old: Settings = serde_json::from_str("{}").unwrap();
        assert!(old.settings_search_in_topbar);
        let off: Settings =
            serde_json::from_str(r#"{"settings_search_in_topbar": false}"#).unwrap();
        assert!(!off.settings_search_in_topbar);
    }

    /// Saved equalizer presets read back as written; files from before them
    /// have none, and a preset without a preamp keeps it at zero (#702).
    #[test]
    fn saved_equalizer_presets_round_trip_and_default_to_none() {
        let settings: Settings = serde_json::from_str(r#"{"zoom": 1.2}"#).unwrap();
        assert!(settings.eq_user_presets.is_empty());
        let settings: Settings = serde_json::from_str(
            r#"{"eq_user_presets":[{"name":"AirPods","preamp_db":-3.0,"bands_db":[1.2,0,-1.9,-2,0,1.6,1.6,2.6,0,-4.4]},{"name":"Old","bands_db":[0,0,0,0,0,0,0,0,0,1]}]}"#,
        )
        .unwrap();
        assert_eq!(settings.eq_user_presets[0].preamp_db, -3.0);
        assert_eq!(settings.eq_user_presets[1].preamp_db, 0.0);
        let again: Settings =
            serde_json::from_str(&serde_json::to_string(&settings).unwrap()).unwrap();
        assert_eq!(again.eq_user_presets, settings.eq_user_presets);
        assert!(settings.eq_spotify_presets.is_empty());
        let imported: Settings = serde_json::from_str(
            r#"{"eq_spotify_presets":[{"name":"Low/High","bands_db":[3,2.4,0.7,0.2,0.1,0,0,0.4,0.9,1.8]}]}"#,
        )
        .unwrap();
        assert_eq!(imported.eq_spotify_presets[0].name, "Low/High");
        let again: Settings =
            serde_json::from_str(&serde_json::to_string(&imported).unwrap()).unwrap();
        assert_eq!(again.eq_spotify_presets, imported.eq_spotify_presets);
    }

    #[test]
    fn older_settings_keep_the_winamp_window_closed_and_get_our_wide_skin() {
        let settings: Settings = serde_json::from_str(r#"{"zoom": 1.2}"#).unwrap();
        assert!(!settings.winamp_window);
        assert!(settings.winamp_show_taskbar);
        assert_eq!(settings.skin.as_deref(), Some(crate::skin::WIDE));
        let chose_classic: Settings = serde_json::from_str(r#"{"skin": null}"#).unwrap();
        assert_eq!(
            chose_classic.skin, None,
            "a saved choice of the classic skin stays"
        );
        assert_eq!(settings.skin_scale, None);
        assert!(!settings.winamp_on_top);
        assert_eq!(settings.vis, super::VisMode::Bars);
        assert!(!settings.playlist_open);
        assert_eq!(settings.playlist_height, 174);
        assert!(!settings.eq_on);
        assert_eq!(settings.eq_bands_db, [0.0; 10]);
        assert_eq!(settings.balance, 0.0);
        assert!(!settings.mono);
        assert!(!settings.playlist_shaded);
        assert!(!settings.eq_shaded);
        assert!(!settings.winamp_shaded);
    }

    #[test]
    fn the_visualiser_cycles_bars_scope_off() {
        use super::VisMode;
        assert_eq!(VisMode::Bars.next(), VisMode::Scope);
        assert_eq!(VisMode::Scope.next(), VisMode::Off);
        assert_eq!(VisMode::Off.next(), VisMode::Bars);
        let settings: Settings = serde_json::from_str(r#"{"vis": "scope"}"#).unwrap();
        assert_eq!(settings.vis, VisMode::Scope);
    }

    #[test]
    fn a_chosen_skin_round_trips() {
        let settings = Settings {
            winamp_window: true,
            skin: Some("Zaxon.wsz".into()),
            skin_scale: Some(3),
            ..Settings::default()
        };
        let json = serde_json::to_string(&settings).unwrap();
        let restored: Settings = serde_json::from_str(&json).unwrap();
        assert_eq!(restored, settings);
    }

    #[test]
    fn hidden_sidebar_round_trips() {
        let settings = Settings {
            sidebar_visible: false,
            ..Settings::default()
        };
        let json = serde_json::to_string(&settings).unwrap();
        let restored: Settings = serde_json::from_str(&json).unwrap();
        assert!(!restored.sidebar_visible);
    }

    #[test]
    fn older_settings_default_to_standard_sidebar() {
        let settings: Settings = serde_json::from_str("{}").unwrap();
        assert!(!settings.sidebar_compact);
    }

    #[test]
    fn compact_sidebar_round_trips() {
        let settings = Settings {
            sidebar_compact: true,
            ..Settings::default()
        };
        let json = serde_json::to_string(&settings).unwrap();
        let restored: Settings = serde_json::from_str(&json).unwrap();
        assert!(restored.sidebar_compact);
    }

    /// Colours of their own, and the colours last chosen, are kept
    /// (round 170); older settings have none.
    #[test]
    fn item_colours_and_recent_colours_round_trip() {
        let old: Settings = serde_json::from_str("{}").unwrap();
        assert!(old.item_colours.is_empty());
        assert!(old.recent_colours.is_empty());
        let mut settings = Settings::default();
        settings
            .item_colours
            .insert("folder:f1".into(), "#E85AB4".into());
        settings
            .item_colours
            .insert("spotify:playlist:pl4".into(), "#3366FF".into());
        settings.recent_colours = vec!["#E85AB4".into(), "#3366FF".into()];
        let json = serde_json::to_string(&settings).unwrap();
        let restored: Settings = serde_json::from_str(&json).unwrap();
        assert_eq!(restored.item_colours, settings.item_colours);
        assert_eq!(restored.recent_colours, settings.recent_colours);
        assert!(restored == settings);
    }

    /// The recycling bin keeps playlists forever unless told otherwise
    /// (round 176), in older settings too, and the choice is kept.
    #[test]
    fn recycle_bin_forever_is_on_by_default_and_round_trips() {
        let old: Settings = serde_json::from_str("{}").unwrap();
        assert!(old.recycle_bin_forever);
        assert!(Settings::default().recycle_bin_forever);
        let settings = Settings {
            recycle_bin_forever: false,
            ..Settings::default()
        };
        let json = serde_json::to_string(&settings).unwrap();
        let restored: Settings = serde_json::from_str(&json).unwrap();
        assert!(!restored.recycle_bin_forever);
        assert!(restored == settings);
    }

    /// Saved palettes and the one in use are kept (round 173); a settings
    /// file from before has none, and keeps its own colors.
    #[test]
    fn colour_palettes_round_trip_and_older_settings_have_none() {
        let old: Settings =
            serde_json::from_str(r##"{"item_colours":{"folder:f1":"#E85AB4"}}"##).unwrap();
        assert!(old.colour_palettes.is_empty());
        assert_eq!(old.colour_palette_in_use, None);
        assert_eq!(old.item_colours["folder:f1"], "#E85AB4");
        let mut settings = Settings::default();
        settings.colour_palettes.push(super::SavedPalette {
            id: 1,
            name: "Mine".into(),
            colours: [("folder:f1".to_string(), "#E85AB4".to_string())].into(),
        });
        settings.colour_palette_in_use = Some(1);
        let json = serde_json::to_string(&settings).unwrap();
        let restored: Settings = serde_json::from_str(&json).unwrap();
        assert_eq!(restored.colour_palettes, settings.colour_palettes);
        assert_eq!(restored.colour_palette_in_use, Some(1));
        assert!(restored == settings);

        // Palettes kept without numbers, or sharing one, get their own, and
        // a palette in use kept by its name reads as none.
        let mut unnumbered: Settings = serde_json::from_str(
            r#"{"colour_palettes":[{"name":"A"},{"id":4,"name":"B"},{"id":4,"name":"C"}],
                "colour_palette_in_use":"A"}"#,
        )
        .unwrap();
        assert_eq!(unnumbered.colour_palette_in_use, None);
        unnumbered.colour_palette_in_use = Some(4);
        unnumbered.number_palettes();
        let ids: Vec<u64> = unnumbered
            .colour_palettes
            .iter()
            .map(|palette| palette.id)
            .collect();
        assert_eq!(ids, [5, 4, 6]);
        assert_eq!(unnumbered.colour_palette_in_use, Some(4));
        assert_eq!(unnumbered.new_palette_id(), 7);
        unnumbered.colour_palette_in_use = Some(9);
        unnumbered.number_palettes();
        assert_eq!(unnumbered.colour_palette_in_use, None, "gone");
    }

    /// The colours last chosen: the newest first, each once, eight at most.
    #[test]
    fn recent_colours_are_capped_at_eight_with_no_duplicates() {
        let mut recent = Vec::new();
        for at in 0..12u8 {
            remember_colour(&mut recent, &format!("#{at:02x}0000"));
        }
        assert_eq!(recent.len(), RECENT_COLOURS);
        assert_eq!(recent[0], "#0B0000", "the newest first, in capitals");
        assert_eq!(recent[7], "#040000");
        remember_colour(&mut recent, "#060000");
        assert_eq!(recent.len(), RECENT_COLOURS, "chosen again, not twice");
        assert_eq!(recent[0], "#060000");
        assert_eq!(recent.iter().filter(|kept| *kept == "#060000").count(), 1);
        remember_colour(&mut recent, "not a colour");
        remember_colour(&mut recent, "#12345");
        assert_eq!(recent[0], "#060000", "nothing else is kept");
    }

    #[test]
    fn library_grid_round_trips_and_older_settings_keep_the_list() {
        let old: Settings = serde_json::from_str("{}").unwrap();
        assert!(!old.sidebar_grid);

        let settings = Settings {
            sidebar_grid: true,
            ..Settings::default()
        };
        let json = serde_json::to_string(&settings).unwrap();
        let restored: Settings = serde_json::from_str(&json).unwrap();
        assert!(restored.sidebar_grid);
    }

    #[test]
    fn older_settings_default_to_standard_tracklist() {
        let settings: Settings = serde_json::from_str("{}").unwrap();
        assert!(!settings.tracklist_compact);
    }

    #[test]
    fn compact_tracklist_round_trips() {
        let settings = Settings {
            tracklist_compact: true,
            ..Settings::default()
        };
        let json = serde_json::to_string(&settings).unwrap();
        let restored: Settings = serde_json::from_str(&json).unwrap();
        assert!(restored.tracklist_compact);
    }

    /// The main window's visualizers draw 60 frames a second until the user
    /// picks another rate, and the rate they pick, uncapped included, is
    /// the rate they get back, without touching MilkDrop's.
    #[test]
    fn the_visualizer_frame_rate_defaults_to_60_and_round_trips() {
        let settings: Settings = serde_json::from_str("{}").unwrap();
        assert_eq!(settings.visualizer_fps, 60);
        assert_eq!(Settings::default().visualizer_fps, 60);
        for rate in [30, 144, 0] {
            let chosen = Settings {
                visualizer_fps: rate,
                ..Settings::default()
            };
            let json = serde_json::to_string(&chosen).unwrap();
            let restored: Settings = serde_json::from_str(&json).unwrap();
            assert_eq!(restored.visualizer_fps, rate);
            assert_eq!(restored.milkdrop_fps, Settings::default().milkdrop_fps);
        }
        let milkdrop_only: Settings =
            serde_json::from_value(serde_json::json!({"milkdrop_fps": 30})).unwrap();
        assert_eq!(
            milkdrop_only.visualizer_fps, 60,
            "MilkDrop's rate is its own"
        );
    }

    /// Older files keep today's colour icon, and the choice round-trips as
    /// a lowercase word (#128).
    #[test]
    fn the_tray_icon_stays_in_colour_unless_chosen_and_round_trips() {
        use super::TrayIcon;
        let settings: Settings = serde_json::from_str("{}").unwrap();
        assert_eq!(settings.tray_icon, TrayIcon::Colour);
        for (choice, word) in [
            (TrayIcon::Colour, "colour"),
            (TrayIcon::White, "white"),
            (TrayIcon::Black, "black"),
        ] {
            let json = serde_json::to_value(Settings {
                tray_icon: choice,
                ..Settings::default()
            })
            .unwrap();
            assert_eq!(json["tray_icon"], word);
            let restored: Settings = serde_json::from_value(json).unwrap();
            assert_eq!(restored.tray_icon, choice);
        }
    }

    /// The player bar opens taller, with its play buttons at the left and
    /// the waveform in the visualizers' colours; each choice is kept.
    #[test]
    fn the_player_bar_defaults_and_round_trips() {
        use super::TransportSide;
        let settings: Settings = serde_json::from_str("{}").unwrap();
        assert_eq!(settings.player_bar_height, 112.0);
        assert_eq!(settings.transport_side, TransportSide::Left);
        assert!(!settings.waveform_rainbow);
        assert!(!settings.waveform_full_width, "the seek bar keeps to a third");
        assert!(settings.player_bar_boxes, "the controls stand on their boxes");
        assert!(
            settings.player_bar_from && settings.player_bar_album,
            "the song's lines beside the cover all show"
        );
        assert!(settings.volume_snap && settings.volume_box);
        assert_eq!(
            settings.waveform_place,
            super::WaveformPlace::Center,
            "the narrow waveform stays in the middle"
        );
        assert!(
            !settings.song_colours,
            "the bar keeps the theme's colours by default"
        );
        let chosen = Settings {
            player_bar_height: 150.0,
            transport_side: TransportSide::Right,
            waveform_rainbow: true,
            waveform_full_width: true,
            player_bar_boxes: false,
            player_bar_from: false,
            player_bar_album: false,
            volume_snap: false,
            volume_box: false,
            song_colours: true,
            waveform_place: super::WaveformPlace::Right,
            ..Settings::default()
        };
        let json = serde_json::to_string(&chosen).unwrap();
        assert!(json.contains("\"transport_side\":\"right\""), "{json}");
        assert!(json.contains("\"waveform_place\":\"right\""), "{json}");
        let restored: Settings = serde_json::from_str(&json).unwrap();
        assert_eq!(restored.player_bar_height, 150.0);
        assert!(!restored.volume_snap && !restored.volume_box);
        assert!(restored.song_colours);
        assert_eq!(restored.transport_side, TransportSide::Right);
        assert!(restored.waveform_rainbow);
        assert!(restored.waveform_full_width);
        assert!(!restored.player_bar_boxes);
        assert!(!restored.player_bar_from && !restored.player_bar_album);
        assert_eq!(restored.waveform_place, super::WaveformPlace::Right);
        for (word, place) in [
            ("left", super::WaveformPlace::Left),
            ("center", super::WaveformPlace::Center),
        ] {
            let read: Settings =
                serde_json::from_str(&format!("{{\"waveform_place\":\"{word}\"}}")).unwrap();
            assert_eq!(read.waveform_place, place);
        }
    }

    /// The arranged player bar (round 179): absent, it is the default and
    /// Snap to places is on; chosen, it comes back as it was; a part this
    /// version doesn't know is left out and the rest kept, and anything
    /// but a list reads as the default, keeping every other setting.
    #[test]
    fn the_arranged_player_bar_round_trips_and_forgives() {
        use super::{BarItem, BarSlot, TransportSide};
        let settings: Settings = serde_json::from_str("{}").unwrap();
        assert!(settings.player_bar_layout.is_none() && settings.player_bar_snap);
        let json = serde_json::to_string(&settings).unwrap();
        assert!(!json.contains("player_bar_layout"), "{json}");
        let mut slots = super::bar_default(TransportSide::Left);
        slots[1].shown = false;
        slots[2].free = Some(0.25);
        let chosen = Settings {
            player_bar_layout: Some(slots.clone()),
            player_bar_snap: false,
            ..Settings::default()
        };
        let json = serde_json::to_string(&chosen).unwrap();
        assert!(
            json.contains("{\"item\":\"transport\",\"shown\":true}"),
            "{json}"
        );
        let restored: Settings = serde_json::from_str(&json).unwrap();
        assert_eq!(restored.player_bar_layout, Some(slots));
        assert!(!restored.player_bar_snap);
        let read: Settings = serde_json::from_str(
            r#"{"player_bar_layout": [{"item": "lyrics"}, {"item": "seek", "free": 0.5}, 7, {"item": "heart", "shown": false}], "volume_box": false}"#,
        )
        .unwrap();
        assert_eq!(
            read.player_bar_layout,
            Some(vec![
                BarSlot {
                    free: Some(0.5),
                    ..BarSlot::new(BarItem::Seek)
                },
                BarSlot {
                    shown: false,
                    ..BarSlot::new(BarItem::Heart)
                },
            ])
        );
        assert!(!read.volume_box);
        let odd: Settings =
            serde_json::from_str(r#"{"player_bar_layout": "sideways", "volume_box": false}"#)
                .unwrap();
        assert!(odd.player_bar_layout.is_none() && !odd.volume_box);
    }

    /// Made whole, an arrangement keeps a part named twice in its first
    /// place, keeps a free part's place inside the bar and brings a part it
    /// lacks in at its default place, after the nearest one before it.
    #[test]
    fn an_arrangement_is_made_whole() {
        use super::{BarItem, BarSlot, TransportSide, bar_default, bar_normalized};
        for side in [TransportSide::Left, TransportSide::Right] {
            assert_eq!(bar_normalized(&[], side), bar_default(side));
            assert_eq!(bar_normalized(&bar_default(side), side), bar_default(side));
        }
        let saved = [
            BarSlot::new(BarItem::Seek),
            BarSlot {
                shown: false,
                ..BarSlot::new(BarItem::Heart)
            },
            BarSlot::new(BarItem::Seek),
            BarSlot {
                free: Some(4.0),
                ..BarSlot::new(BarItem::Mute)
            },
            BarSlot {
                free: Some(f32::NAN),
                ..BarSlot::new(BarItem::Cover)
            },
            BarSlot::new(BarItem::Heart),
        ];
        let whole = bar_normalized(&saved, TransportSide::Left);
        let items: Vec<BarItem> = whole.iter().map(|slot| slot.item).collect();
        assert_eq!(
            items,
            [
                BarItem::Transport,
                BarItem::Seek,
                BarItem::Volume,
                BarItem::Heart,
                BarItem::Add,
                BarItem::Mute,
                BarItem::Percent,
                BarItem::Cover,
                BarItem::Words,
            ]
        );
        let slot = |item: BarItem| {
            whole
                .iter()
                .find(|slot| slot.item == item)
                .copied()
                .unwrap()
        };
        assert!(!slot(BarItem::Heart).shown, "the first Heart is kept");
        assert_eq!(slot(BarItem::Mute).free, Some(1.0));
        assert_eq!(slot(BarItem::Cover).free, None);
        assert!(slot(BarItem::Add).shown && slot(BarItem::Add).free.is_none());
    }

    /// A place or side this version does not know falls back to its
    /// default and keeps every other setting; so does round 177's mute
    /// button setting, gone again, in a file that still holds it.
    #[test]
    fn an_unknown_waveform_place_or_transport_side_keeps_the_other_settings() {
        let read: Settings = serde_json::from_str(
            r#"{"waveform_place": "bogus", "transport_side": "up", "volume_box": false, "mute_button": true, "song_colours": true}"#,
        )
        .unwrap();
        assert_eq!(read.waveform_place, super::WaveformPlace::Center);
        assert_eq!(read.transport_side, super::TransportSide::Left);
        assert!(!read.volume_box);
        assert!(read.song_colours);
    }

    #[test]
    fn the_waveform_seek_bar_is_on_by_default_and_round_trips() {
        let settings: Settings = serde_json::from_str("{}").unwrap();
        assert!(settings.waveform_seek);
        let on = Settings {
            waveform_seek: true,
            ..Settings::default()
        };
        let json = serde_json::to_string(&on).unwrap();
        let restored: Settings = serde_json::from_str(&json).unwrap();
        assert!(restored.waveform_seek);
    }

    #[test]
    fn the_player_bar_visualizer_is_opt_in_and_round_trips() {
        use super::PlayerBarVis;
        let settings: Settings = serde_json::from_str("{}").unwrap();
        assert_eq!(settings.player_bar_vis, PlayerBarVis::Off);
        assert!(settings.player_bar_vis_click);
        let disabled = Settings {
            player_bar_vis_click: false,
            ..Settings::default()
        };
        let json = serde_json::to_string(&disabled).unwrap();
        let restored: Settings = serde_json::from_str(&json).unwrap();
        assert!(!restored.player_bar_vis_click);
        for mode in [
            PlayerBarVis::Spectrum,
            PlayerBarVis::Waveform,
            PlayerBarVis::Both,
        ] {
            let settings = Settings {
                player_bar_vis: mode,
                ..Settings::default()
            };
            let json = serde_json::to_string(&settings).unwrap();
            let restored: Settings = serde_json::from_str(&json).unwrap();
            assert_eq!(restored.player_bar_vis, mode);
        }
        let spectrum: Settings = serde_json::from_str(r#"{"player_bar_vis":"spectrum"}"#).unwrap();
        assert_eq!(spectrum.player_bar_vis, PlayerBarVis::Spectrum);
        assert_eq!(PlayerBarVis::Off.next(), PlayerBarVis::Spectrum);
        assert_eq!(PlayerBarVis::Spectrum.next(), PlayerBarVis::Waveform);
        assert_eq!(PlayerBarVis::Waveform.next(), PlayerBarVis::Both);
        assert_eq!(PlayerBarVis::Both.next(), PlayerBarVis::Off);
    }

    #[test]
    fn the_visualizer_fades_unless_told_otherwise_and_the_top_edge_is_gone() {
        use super::VisWithWave;
        assert_eq!(Settings::default().vis_with_wave, VisWithWave::Fade);
        let old: Settings = serde_json::from_str("{}").unwrap();
        assert_eq!(old.vis_with_wave, VisWithWave::Fade);
        let edge: Settings = serde_json::from_str(r#"{"vis_with_wave":"edge"}"#).unwrap();
        assert_eq!(edge.vis_with_wave, VisWithWave::Fade);
        for way in [VisWithWave::Fade, VisWithWave::Strip] {
            let restored: Settings = serde_json::from_str(
                &serde_json::to_string(&Settings {
                    vis_with_wave: way,
                    ..Settings::default()
                })
                .unwrap(),
            )
            .unwrap();
            assert_eq!(restored.vis_with_wave, way);
        }
        let strip: Settings = serde_json::from_str(r#"{"vis_with_wave":"strip"}"#).unwrap();
        assert_eq!(strip.vis_with_wave, VisWithWave::Strip);
    }

    #[test]
    fn older_settings_keep_the_chosen_skin() {
        let settings: Settings = serde_json::from_str(r#"{"skin":"A.wsz"}"#).unwrap();
        assert!(!settings.random_skin);
        assert_eq!(settings.skin.as_deref(), Some("A.wsz"));
    }

    #[test]
    fn middle_click_autoscroll_is_opt_in_and_round_trips() {
        let settings: Settings = serde_json::from_str("{}").unwrap();
        assert!(!settings.middle_click_autoscroll);
        let settings = Settings {
            middle_click_autoscroll: true,
            ..Settings::default()
        };
        let json = serde_json::to_string(&settings).unwrap();
        let restored: Settings = serde_json::from_str(&json).unwrap();
        assert!(restored.middle_click_autoscroll);
    }

    #[test]
    fn older_settings_use_the_system_proxy() {
        let settings: Settings = serde_json::from_str("{}").unwrap();
        assert_eq!(settings.proxy_mode, super::ProxyMode::System);
        assert!(settings.proxy_host.is_empty());
        assert!(settings.proxy_port.is_empty());
        assert!(settings.proxy_username.is_empty());
        assert!(settings.proxy_password.is_empty());
        assert_eq!(settings.proxy_config().unwrap(), super::ProxyConfig::System);
    }

    #[test]
    fn a_proxy_round_trips_through_settings() {
        let settings = Settings {
            proxy_mode: super::ProxyMode::Socks,
            proxy_host: "127.0.0.1".into(),
            proxy_port: "1080".into(),
            proxy_username: "alice".into(),
            proxy_password: "secret".into(),
            ..Settings::default()
        };
        let json = serde_json::to_string(&settings).unwrap();
        let restored: Settings = serde_json::from_str(&json).unwrap();
        assert_eq!(restored.proxy_mode, settings.proxy_mode);
        assert_eq!(restored.proxy_host, settings.proxy_host);
        assert_eq!(restored.proxy_port, settings.proxy_port);
        assert_eq!(restored.proxy_username, settings.proxy_username);
        assert!(restored.proxy_password.is_empty());
        assert!(json.contains("socks"));
        assert!(json.contains("127.0.0.1"));
        assert!(json.contains("1080"));
        assert!(json.contains("alice"));
        assert!(!json.contains("secret"));
        assert!(!json.contains("proxy_password"));
        assert!(!json.contains("\"proxy\":"));
    }

    #[test]
    fn settings_debug_keeps_proxy_credentials_private() {
        let settings = Settings {
            proxy_username: "private-proxy-user".into(),
            proxy_password: "private-proxy-password".into(),
            ..Default::default()
        };
        let debug = format!("{settings:?}");
        assert!(!debug.contains("private-proxy-user"));
        assert!(!debug.contains("private-proxy-password"));
    }

    #[test]
    fn a_saved_proxy_password_is_bound_to_its_endpoint_and_username() {
        let original = Settings {
            proxy_mode: super::ProxyMode::Http,
            proxy_host: "127.0.0.1".into(),
            proxy_port: "8080".into(),
            proxy_username: "dummy-user".into(),
            proxy_password: " dummy-private-password\n".into(),
            ..Default::default()
        };
        let password = original.proxy_password_record().unwrap().unwrap();
        let mut restored = original.clone();
        restored.proxy_password.clear();
        assert!(restored.restore_proxy_password(&password));
        assert_eq!(restored.proxy_password, original.proxy_password);
        for (host, port, username) in [
            ("other.invalid", "8080", "dummy-user"),
            ("127.0.0.1", "8081", "dummy-user"),
            ("127.0.0.1", "8080", "other-user"),
        ] {
            let mut changed = Settings {
                proxy_host: host.into(),
                proxy_port: port.into(),
                proxy_username: username.into(),
                ..restored.clone()
            };
            changed.proxy_password.clear();
            assert!(!changed.restore_proxy_password(&password));
            assert!(changed.proxy_password.is_empty());
        }
        assert!(
            !serde_json::to_string(&restored)
                .unwrap()
                .contains("dummy-private-password")
        );
    }

    #[test]
    fn an_empty_proxy_is_omitted_from_the_file() {
        let json = serde_json::to_string(&Settings::default()).unwrap();
        assert!(!json.contains("proxy"));
    }

    #[test]
    fn off_is_written_and_round_trips() {
        let settings = Settings {
            proxy_mode: super::ProxyMode::Off,
            ..Settings::default()
        };
        let json = serde_json::to_string(&settings).unwrap();
        assert!(json.contains("\"off\""));
        let restored: Settings = serde_json::from_str(&json).unwrap();
        assert_eq!(restored.proxy_mode, super::ProxyMode::Off);
        assert_eq!(restored.proxy_config().unwrap(), super::ProxyConfig::Off);
    }

    #[test]
    fn a_legacy_socks_url_becomes_socks_mode() {
        let dir = std::env::temp_dir().join(format!("spotifast-proxy-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let path = dir.join("settings.json");
        std::fs::write(
            &path,
            r#"{"proxy":"socks5://127.0.0.1:1080","proxy_username":"alice"}"#,
        )
        .unwrap();
        let settings = Settings::load(&path);
        assert_eq!(settings.proxy_mode, super::ProxyMode::Socks);
        assert_eq!(settings.proxy_host, "127.0.0.1");
        assert_eq!(settings.proxy_port, "1080");
        let super::ProxyConfig::Socks(manual) = settings.proxy_config().unwrap() else {
            panic!("expected a SOCKS proxy");
        };
        assert_eq!(manual.redacted().scheme(), "socks5h");
        assert_eq!(manual.redacted().host_str(), Some("127.0.0.1"));
        assert_eq!(manual.redacted().port(), Some(1080));
        assert!(manual.redacted().username().is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn http_and_socks_parse_a_host_and_port() {
        let http = super::ManualProxy::parse(super::ManualKind::Http, "127.0.0.1", "7890", "", "")
            .unwrap();
        assert_eq!(http.redacted().as_str(), "http://127.0.0.1:7890/");
        assert!(
            super::ProxyConfig::Http(http.clone())
                .librespot_url()
                .is_some()
        );

        let socks =
            super::ManualProxy::parse(super::ManualKind::Socks, "127.0.0.1", "1080", "", "")
                .unwrap();
        assert_eq!(socks.redacted().scheme(), "socks5h");
        assert_eq!(socks.redacted().port(), Some(1080));
        assert_eq!(super::ProxyConfig::Socks(socks).librespot_url(), None);
    }

    #[test]
    fn engine_only_accepts_plain_http_proxy_urls() {
        assert_eq!(super::ProxyConfig::Off.librespot_url(), None);
        let http_uri: http::Uri = "http://127.0.0.1:8080".parse().unwrap();
        let https_uri: http::Uri = "https://127.0.0.1:8080".parse().unwrap();
        let socks_uri: http::Uri = "socks5://127.0.0.1:1080".parse().unwrap();
        assert!(super::http_proxy_from_uri(&http_uri).is_some());
        assert!(super::http_proxy_from_uri(&https_uri).is_none());
        assert!(super::http_proxy_from_uri(&socks_uri).is_none());
    }

    #[test]
    fn proxy_credentials_stay_opaque_and_out_of_urls() {
        let proxy = super::ManualProxy::parse(
            super::ManualKind::Http,
            "127.0.0.1",
            "7890",
            "alice/name",
            " secret/with spaces ",
        )
        .unwrap();
        let redacted = proxy.redacted();
        assert!(redacted.username().is_empty());
        assert_eq!(redacted.password(), None);
        assert_eq!(proxy.username, "alice/name");
        assert_eq!(proxy.password, " secret/with spaces ");
        assert_eq!(
            super::ProxyConfig::Http(proxy.clone()).librespot_url(),
            None
        );
        let debug = format!("{proxy:?}");
        assert!(!debug.contains("alice"));
        assert!(!debug.contains("secret"));
    }

    #[test]
    fn system_proxy_authentication_and_tls_endpoints_stay_out_of_librespot() {
        let authenticated = hyper_util::client::proxy::matcher::Matcher::builder()
            .all("http://alice:secret@127.0.0.1:8080")
            .build();
        let destination = http::Uri::from_static("https://apresolve.spotify.com");
        let intercept = authenticated.intercept(&destination).unwrap();
        assert!(super::librespot_system_proxy(&intercept).is_none());

        let tls = hyper_util::client::proxy::matcher::Matcher::builder()
            .all("https://127.0.0.1:8080")
            .build();
        let intercept = tls.intercept(&destination).unwrap();
        assert!(super::librespot_system_proxy(&intercept).is_none());
    }

    #[test]
    fn proxy_parse_rejects_a_missing_host_or_port() {
        assert!(
            super::ManualProxy::parse(super::ManualKind::Http, "", "8080", "", "")
                .unwrap_err()
                .contains("host")
        );
        assert!(
            super::ManualProxy::parse(super::ManualKind::Http, "127.0.0.1", "", "", "")
                .unwrap_err()
                .contains("port")
        );
        assert!(
            super::ManualProxy::parse(super::ManualKind::Http, "127.0.0.1", "abc", "", "")
                .unwrap_err()
                .contains("number")
        );
        assert!(
            super::ManualProxy::parse(super::ManualKind::Http, "not a host", "1080", "", "")
                .unwrap_err()
                .contains("hostname")
        );
        assert!(
            super::ManualProxy::parse(super::ManualKind::Http, "127.0.0.1", "0", "", "")
                .unwrap_err()
                .contains("65535")
        );
        assert!(
            super::ManualProxy::parse(super::ManualKind::Http, "127.0.0.1", "65536", "", "")
                .unwrap_err()
                .contains("65535")
        );
        super::ManualProxy::parse(super::ManualKind::Http, "localhost", "8080", "", "").unwrap();
        super::ManualProxy::parse(super::ManualKind::Http, "::1", "8080", "", "").unwrap();
    }

    #[test]
    fn personal_app_nudge_time_is_backward_compatible_and_round_trips() {
        let older: Settings = serde_json::from_str("{}").unwrap();
        assert_eq!(older.personal_app_nudge_at, None);
        assert!(!older.personal_app_intro_seen);

        let settings = Settings {
            personal_app_nudge_at: Some("2026-09-03T15:00:00Z".into()),
            personal_app_intro_seen: true,
            ..Settings::default()
        };
        let json = serde_json::to_string(&settings).unwrap();
        let restored: Settings = serde_json::from_str(&json).unwrap();
        assert_eq!(
            restored.personal_app_nudge_at,
            settings.personal_app_nudge_at
        );
        assert!(restored.personal_app_intro_seen);
    }

    #[test]
    fn slow_app_banner_state_is_backward_compatible_and_round_trips() {
        let older: Settings = serde_json::from_str(r#"{"personal_app_intro_seen":true}"#).unwrap();
        assert_eq!(older.slow_app_banner, super::SlowAppBanner::default());
        assert_eq!(older.slow_app_banner.dismissals, 0);
        let partial: Settings =
            serde_json::from_str(r#"{"slow_app_banner":{"dismissals":2}}"#).unwrap();
        assert_eq!(partial.slow_app_banner.dismissals, 2);
        assert_eq!(partial.slow_app_banner.shown_at, None);

        let settings = Settings {
            slow_app_banner: super::SlowAppBanner {
                shown_at: Some("2026-10-21T09:00:00Z".into()),
                dismissals: 1,
            },
            ..Settings::default()
        };
        let json = serde_json::to_string(&settings).unwrap();
        let restored: Settings = serde_json::from_str(&json).unwrap();
        assert_eq!(restored.slow_app_banner, settings.slow_app_banner);
    }
}

/// The last playlist tree received for one account.
///
/// Only folder order is cached. Edit grants must always come from the live
/// session because they can be revoked.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CachedRootlist {
    pub account_id: String,
    pub entries: Vec<crate::player::RootlistEntry>,
}

/// The pins Spotify last reported for an account, by URI in its order, so
/// the sidebar shows them from the start rather than switch over once the
/// session reads them again.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CachedPins {
    pub account_id: String,
    pub uris: Vec<String>,
}

/// A pane after the middle's, as the session keeps it.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SavedPane {
    pub page: String,
    pub width: f32,
}

/// Restorable UI session: what was open when the app last closed.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SessionState {
    /// One-time player setup, including for installations upgraded from before Soloist.
    pub soloist_onboarding: SoloistOnboarding,
    /// Separate Mac output fader. Absent in older sessions means unity gain.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub soloist_output_volume: Option<u8>,
    /// The level Soloist's player was left at; it forgets it between launches.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub soloist_volume: Option<u8>,
    /// Recent explicit output choices, scoped to the verified Spotify account.
    pub device_history: crate::device_history::DeviceHistory,
    pub last_page: Option<String>,
    /// The page the Library's pane held in place of the Library.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub library_page: Option<String>,
    /// The panes after the middle's, in their order: their pages and widths.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub extra_panes: Vec<SavedPane>,
    /// Context URIs most recently played, newest first.
    pub recent_contexts: Vec<String>,
    /// What was playing when the app closed, to resume from a cold start.
    pub last_context: Option<String>,
    pub last_track: Option<String>,
    pub last_position_ms: u32,
    /// When, in Unix seconds, the session was saved while this computer
    /// played it: a start soon after picks it up playing at the same place.
    /// `None` when it was paused, which a start leaves paused.
    pub last_playing_at: Option<u64>,
    /// Manually queued songs to restore with the remembered track.
    ///
    /// Context rows are excluded to prevent duplicates. This replaced the old
    /// `last_queue` field, so sessions using that field restore no added rows.
    pub last_added_queue: Vec<String>,
    /// Queue rows displayed on the next start. Playback restores manual rows
    /// from `last_added_queue`; it does not enqueue this list.
    pub last_queue_rows: Vec<crate::api::models::PlayableItem>,
    /// Sidebar folders rolled up, by their rootlist ids.
    pub collapsed_folders: Vec<String>,
    /// Last good playlist tree, scoped to the account that supplied it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rootlist: Option<CachedRootlist>,
    /// Last pins read from Spotify, scoped to the account that has them.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub spotify_pins: Option<CachedPins>,
    /// Shuffle mode saved across contexts and restarts.
    pub shuffle_on: bool,
    /// Local repeat mode ("off", "context" or "track") saved across
    /// restarts. Sessions saved before it existed read as off.
    pub repeat: String,
    /// Each table's chosen sort, by encoded page, restored at start.
    pub sorts: Vec<(String, crate::model::TableSort)>,
    /// How far down each playlist and Liked Songs was last seen, by encoded
    /// page, at their top left out.
    pub page_offsets: Vec<(String, f32)>,
    /// Last window inner size, to restore on next launch. Logical pixels
    /// (points at zoom 1) since fastframe-shell's `Geometry`; earlier
    /// versions saved points at the interface zoom, the same at zoom 1.
    pub window_size: Option<[f32; 2]>,
    /// Last window position, to restore on next launch: the outer frame's
    /// corner, the content's on macOS.
    pub window_pos: Option<[f32; 2]>,
    /// Whether the window was maximized; `window_size` and `window_pos`
    /// stay those of the normal window behind it.
    pub window_maximized: bool,
    /// Whether the queue panel was open.
    pub queue_open: Option<bool>,
    /// Whether the lyrics panel was open.
    pub lyrics_open: Option<bool>,
    /// Whether the lyrics were in a window of their own.
    pub lyrics_popout: Option<bool>,
    /// That window's inner size.
    pub lyrics_popout_size: Option<[f32; 2]>,
    /// That window's position, as the main window's is kept.
    pub lyrics_popout_pos: Option<[f32; 2]>,
    /// Whether the listening activity panel was open.
    pub friends_open: Option<bool>,
    /// Which tab the queue panel showed: `queue` or `recents`.
    pub queue_tab: Option<String>,
    /// Last outer position of the Winamp window.
    pub winamp_pos: Option<[f32; 2]>,
    /// Last outer position of the MilkDrop window.
    pub milkdrop_pos: Option<[f32; 2]>,
    /// The window mode fullscreen lyrics left, when the app closed while
    /// showing them. eframe restores the window full screen, so the next
    /// start returns it to this mode instead.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lyrics_fullscreen_from: Option<WindowMode>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SoloistOnboarding {
    #[default]
    Welcome,
    Setup,
    Complete,
}

impl SoloistOnboarding {
    /// Existing Soloist listeners have already chosen. An interrupted setup
    /// resumes even if its download enabled the player before the app closed.
    pub fn restore(self, enabled: bool) -> Self {
        if enabled && self == Self::Welcome {
            Self::Complete
        } else {
            self
        }
    }
}

/// Whether a window was full screen, and whether it was maximized.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct WindowMode {
    pub fullscreen: bool,
    pub maximized: bool,
}

impl SessionState {
    pub fn load(path: &Path) -> Self {
        std::fs::read_to_string(path)
            .ok()
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_default()
    }

    /// The session as its file holds it.
    pub fn encode(&self) -> Option<String> {
        serde_json::to_string(self)
            .map_err(|error| log::warn!("unable to encode session: {error}"))
            .ok()
    }

    /// Writes the session and waits for the disk. The app saves through
    /// its [`fastframe_file::Writer`] instead.
    pub fn save(&self, path: &Path) {
        let Some(text) = self.encode() else { return };
        if let Err(error) = fastframe_file::write(path, text) {
            log::warn!("unable to save session to {}: {error}", path.display());
        }
    }
}

#[cfg(test)]
mod session_tests {
    use super::{CachedRootlist, SessionState, SoloistOnboarding};
    use crate::player::RootlistEntry;

    #[test]
    fn soloist_output_volume_restores_without_changing_old_sessions() {
        let old: SessionState = serde_json::from_str("{}").unwrap();
        assert_eq!(old.soloist_output_volume, None);
        for volume in [0, 25, 100] {
            let session = SessionState {
                soloist_output_volume: Some(volume),
                ..old.clone()
            };
            let saved: SessionState = serde_json::from_str(&session.encode().unwrap()).unwrap();
            assert_eq!(saved.soloist_output_volume, Some(volume));
            let session = SessionState {
                soloist_volume: Some(volume),
                ..old.clone()
            };
            let saved: SessionState = serde_json::from_str(&session.encode().unwrap()).unwrap();
            assert_eq!(saved.soloist_volume, Some(volume));
        }
    }

    #[test]
    fn player_setup_migrates_old_sessions_and_resumes_an_interrupted_setup() {
        let old: SessionState = serde_json::from_str(r#"{"last_page":"home"}"#).unwrap();
        assert_eq!(
            old.soloist_onboarding.restore(false),
            SoloistOnboarding::Welcome
        );
        assert_eq!(
            old.soloist_onboarding.restore(true),
            SoloistOnboarding::Complete
        );
        for state in [SoloistOnboarding::Setup, SoloistOnboarding::Complete] {
            let session = SessionState {
                soloist_onboarding: state,
                ..old.clone()
            };
            let saved: SessionState = serde_json::from_str(&session.encode().unwrap()).unwrap();
            assert_eq!(saved.soloist_onboarding.restore(true), state);
            assert_eq!(saved.soloist_onboarding.restore(false), state);
        }
    }

    /// A session saved before the maximized state was remembered keeps its
    /// window size and positions, and reads as an ordinary window.
    #[test]
    fn old_sessions_keep_their_window_geometry() {
        let state: SessionState = serde_json::from_str(
            r#"{"window_size":[1100.0,700.0],"window_pos":[100.0,150.0],"winamp_pos":[300.0,200.0]}"#,
        )
        .unwrap();
        assert_eq!(state.window_size, Some([1100.0, 700.0]));
        assert_eq!(state.window_pos, Some([100.0, 150.0]));
        assert!(!state.window_maximized);
        assert_eq!(state.winamp_pos, Some([300.0, 200.0]));
    }

    #[test]
    fn old_sessions_without_a_playlist_tree_remain_readable() {
        let state: SessionState = serde_json::from_str(r#"{"last_page":"home"}"#).unwrap();
        assert_eq!(state.last_page.as_deref(), Some("home"));
        assert_eq!(state.rootlist, None);
        assert_eq!(
            crate::player::RepeatMode::from_api(&state.repeat),
            crate::player::RepeatMode::Off,
            "no saved repeat mode is off"
        );
    }

    #[test]
    fn the_repeat_mode_round_trips() {
        let state = SessionState {
            repeat: crate::player::RepeatMode::Track.api_name().into(),
            ..SessionState::default()
        };
        let json = serde_json::to_string(&state).unwrap();
        let read = serde_json::from_str::<SessionState>(&json).unwrap();
        assert_eq!(
            crate::player::RepeatMode::from_api(&read.repeat),
            crate::player::RepeatMode::Track
        );
    }

    #[test]
    fn the_playlist_tree_round_trips_with_its_account() {
        let state = SessionState {
            rootlist: Some(CachedRootlist {
                account_id: "listener".into(),
                entries: vec![
                    RootlistEntry::FolderStart {
                        id: "folder".into(),
                        name: "Favorites".into(),
                    },
                    RootlistEntry::Playlist("spotify:playlist:one".into()),
                    RootlistEntry::FolderEnd,
                ],
            }),
            ..SessionState::default()
        };

        let json = serde_json::to_string(&state).unwrap();
        assert_eq!(serde_json::from_str::<SessionState>(&json).unwrap(), state);
    }

    #[test]
    fn a_new_session_atomically_replaces_the_previous_one() {
        let root = std::env::temp_dir().join(format!(
            "spotifast-session-test-{}-{:?}",
            std::process::id(),
            std::thread::current().id()
        ));
        let path = root.join("session.json");
        let state = |page: &str| SessionState {
            last_page: Some(page.into()),
            ..SessionState::default()
        };

        state("home").save(&path);
        state("liked").save(&path);

        assert_eq!(
            SessionState::load(&path).last_page.as_deref(),
            Some("liked")
        );
        assert!(crate::util::temporary_files(path.parent().unwrap()).is_empty());
        let _ = std::fs::remove_dir_all(root);
    }
}

#[cfg(test)]
mod side_panel_tests {
    use super::*;

    fn at(panel: SidePanel, edge: PanelEdge) -> PanelPlace {
        PanelPlace { panel, edge }
    }

    /// Every panel stands somewhere once; an older file's missing ones
    /// stand at the right, the Library at the left edge, and side by side
    /// is on by default.
    #[test]
    fn every_side_panel_has_one_place() {
        use PanelEdge::{Left, Right};
        use SidePanel::{Friends, Library, Lyrics, Queue};
        assert_eq!(
            side_panel_places(&[]),
            [
                at(Library, Left),
                at(Queue, Right),
                at(Lyrics, Right),
                at(Friends, Right)
            ]
        );
        assert_eq!(
            side_panel_places(&[at(Lyrics, Left), at(Lyrics, Right)]),
            [
                at(Library, Left),
                at(Lyrics, Left),
                at(Queue, Right),
                at(Friends, Right)
            ],
            "the Library stays outside a panel already moved left"
        );
        assert_eq!(
            side_panel_places(&[at(Queue, Right), at(Library, Right)])[..2],
            [at(Queue, Right), at(Library, Right)],
            "a Library moved right stays there"
        );
        let older: Settings = serde_json::from_str("{}").unwrap();
        assert!(older.stack_side_panels);
        assert_eq!(side_panel_places(&older.side_panels).len(), 4);
    }

    /// A panel moved goes to its edge before the panel counted, or after
    /// them all, and leaves where it was.
    #[test]
    fn a_side_panel_moves_to_its_edge_and_place() {
        use PanelEdge::{Left, Right};
        use SidePanel::{Friends, Library, Lyrics, Queue};
        let along = |places: &[PanelPlace], edge: PanelEdge| -> Vec<SidePanel> {
            places
                .iter()
                .filter(|place| place.edge == edge)
                .map(|place| place.panel)
                .collect()
        };
        let places = side_panel_places(&[]);
        let moved = place_side_panel(&places, Lyrics, Left, 0);
        assert_eq!(along(&moved, Left), [Lyrics, Library]);
        assert_eq!(along(&moved, Right), [Queue, Friends]);
        let moved = place_side_panel(&moved, Friends, Right, 0);
        assert_eq!(along(&moved, Right), [Friends, Queue]);
        let moved = place_side_panel(&moved, Queue, Left, 5);
        assert_eq!(along(&moved, Left), [Lyrics, Library, Queue]);
        let moved = place_side_panel(&moved, Library, Right, 1);
        assert_eq!(along(&moved, Left), [Lyrics, Queue]);
        assert_eq!(along(&moved, Right), [Friends, Library]);
        let kept: Settings = serde_json::from_str(
            &serde_json::to_string(&Settings {
                side_panels: moved.clone(),
                ..Settings::default()
            })
            .unwrap(),
        )
        .unwrap();
        assert_eq!(kept.side_panels, moved);
    }
}
