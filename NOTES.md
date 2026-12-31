# Notes

Decisions for this fork's own features, with dates, so later work follows
them. The product and contribution rules stay in `CONTRIBUTING.md` and
`AGENTS.md`.

## Vacuum (Unfamiliar Sounds in the app)

The Unfamiliar Sounds Firefox extension, brought into the app as Vacuum.
The reference implementation is the extension itself; its handoff notes
record its own decisions and three rounds of adversarial grading.

### 29 October 2026

- **Name:** the feature is called Vacuum. The fixed strings inside the
  derivation (`unfamiliar sounds seed:`, `picture:`) keep the extension's
  name, or stand-ins would stop matching.
- **Parity:** feature parity with the extension is the goal. Browser-only
  parts have no counterpart: the container, closing tabs when switching
  off, and asking how to open links. The toolbar button and Alt+Shift+D
  become the account menu's Vacuum item and the same shortcut. A top-bar
  button was tried and left out: with it, the search field fell below its
  readable width in the narrowest window.
- **Derivation:** ported exactly from `core/derive.js` and `core/museums.js`.
  `src/vacuum/golden-vectors.json` holds the extension's own outputs for two
  test seeds; every value is checked by a test. Names are keyed by the name
  shown, pictures by Spotify ID. Songs, podcasts, episodes and audiobooks
  are named in the album name space, as the extension does.
- **Shared seed:** committed, lightly scrambled (`src/vacuum/shared_seed.rs`),
  as decided on 29 October 2026. It is never shown, logged, put in settings
  or docs, or printed by a test. It ships in the app, as it does in the
  extension.
- **Design:** names and pictures are replaced where they are drawn (the
  brief's design b). The app keeps its real data, so search, scoring a game
  and switching off need nothing re-fetched. Views call `shown_*` helpers
  (`src/vacuum/shown.rs`) or the gate (`src/vacuum/gate.rs`); logic keeps
  the real fields. The gate fails closed: a name it cannot derive is shown
  as `???`.
- **Levels:** the gate has two levels besides off: Disguised (Vacuum) and
  Blanked (`???` and black squares), for the guessing game.
- **Years:** release years and dates stay real, as in the extension.
- **Lyrics:** shown with the names Vacuum knows swapped.
- **Approved by the user:** the museum requests (The Met, the Art Institute
  of Chicago, the Cleveland Museum of Art and their image hosts) and the
  `unicode-normalization` crate. `regex` and `resvg` were already built for
  other crates.
- **Leak scan:** `demo::tests::vacuum_shows_no_real_name_or_picture_anywhere`
  walks every page and panel of the demo with Vacuum on and everything of
  your own replaced too, and fails on any real name drawn, given to the
  screen reader, put in the window title, the media controls or the command
  line, or any real picture asked for.

### Guessing game, 29 October 2026

- **Decisions (the user):** a song without synced lyrics is guessed until a
  fifth of the way in; a game plays from a source picked per game; the
  stats show after 10 songs; points are independent per category (title
  1, artist 2, album 3, year 4, version 5).
- **Mine, from the briefs:** Name it defaults to Blanked; only typed rounds
  count in the stats; a song joined late (more than 5 seconds in) gets 30
  seconds; a miss is the title missed, or the wrong cover or colour; it
  comes back after a day, then, got right each time, after 3 and 7 days, and
  plays first. A miss when due starts it over; a miss before it is due
  changes nothing. A round skipped or ended before its reveal is not kept,
  nor one that cannot be scored (no cover read, too few covers). Numbers in
  typed answers must be exact; a version's words may come in any order. The version is read from Spotify's title, never
  guessed. The cover grid offers covers of other albums in the game, and the
  main colour is the largest of twelve colour bins over a small copy of the
  cover, a close second counting too.
- **Hiding:** the game puts Vacuum's gate at its level while a song is
  guessed, and while a song of the game not yet guessed plays before its
  round begins (so Next shows nothing real for a frame), Vacuum on or off,
  and lets it go at the reveal. Blanked hides every name in the app, not
  only the playing song's. The queue is hidden for the whole game unless the
  game shows real names. With Vacuum off, a blanked game's gate is light: it
  learns and reads nothing, and the search box keeps what was typed. A song
  outside the game, or one guessed already (Previous), is not hidden or
  guessed. Shuffle is turned off for the game and given back at its end.
- **Lyrics:** the game asks for each song's lyrics, panel open or not, to
  time the deadline; how-it-connects says so.
- **Kept:** `game.json` in the state folder; the game's setup is kept there,
  not as a setting.

### Sirensong, 29 October 2026

- **Decision (the user):** a full rename to Sirensong: the binary, the data
  folders (migrated), the installer and all text.
- **The binary** is `sirensong` (`sirensong.exe`); the package and library
  keep the name `spotifast`, so the code's paths and history stay readable.
- **Folders:** `paolino/sirensong` on every platform, and `sirensong-data`
  for a portable copy. The first start of an installed copy brings over the
  old config and state: the old state folder records its credential profile
  first, so the copy keeps the sign-in. Both folders are copied in full beside
  their places before anything moves in, and `migrated-from-spotifast` is
  written in the new state last; `migrating-from-spotifast`, written before
  the copy starts, makes every later start try again, replacing what an
  unfinished attempt left. A first start with no Spotifast folders, or with
  Sirensong's own data and no attempt under way, writes the marker and
  brings nothing over, so Sirensong's data is never replaced. Then the cache moves, the
  window's place is copied, the Windows start at login moves from the name
  Spotifast to Sirensong (on Linux, outside Flatpak, it is pointed at the
  new program), and a Connect name left at Spotifast's default becomes
  Sirensong. A portable `spotifast-data` folder is not brought over.
- **Updates:** Sirensong never installs upstream Spotifast over itself. The
  fork's installers carry `sirensong-installer.txt`, which the updater
  (still configured for upstream releases) does not take for an install it
  may update, and AppImages do not update themselves. It still tells you of
  upstream releases, so its three update messages name Spotifast.
- **Versions:** shown as `Sirensong mod 14 · Spotifast 0.14.1`: the fork's
  own version, then the upstream release it is built on.
- **Kept as Spotifast:** the credential store's service name (renaming it
  would sign everyone out); the Linux desktop entry, icon, Flatpak id and
  MPRIS bus name (`spotifast`), whose packaging and permissions are keyed to
  them, with only the names shown changed; the installers' registry
  identity, AppId and GUIDs (the MSI's name shown is Sirensong); release
  asset names; Omarchy's palette file and variables; links to
  spotifast.rocks and crmne/spotifast; the built-in Winamp skin's own name;
  developer docs (CONTRIBUTING, AGENTS, PACKAGING) and the download and
  packaging pages, which describe upstream.
- **Translations:** the name is not translated anywhere. Korean particles
  and Turkish suffixes follow the new name (이/을/은/과, 'un/'u/'a).

### Upstream 0.15.0, 1 November 2026

- **Decision (the user):** upstream releases come in by merging their tag
  into `main`, not by rebasing the fork onto them. This one is mod 15, built
  on Spotifast 0.15.0.
- **Names:** upstream's new text follows the Sirensong rename: the
  translation catalogs, the Soloist setup and settings, the Soloist guide,
  the names of the audio devices Soloist creates (`Sirensong Soloist`), and
  the Soloist preview build's app, zip and read-me, which ship this fork's
  binary.
  Update notices and the download and packaging pages still describe
  upstream, as before.
- **Soloist** (Spotify's own player, which upstream offers after sign-in)
  is taken as upstream ships it. Vacuum and the guessing game hide names
  where Sirensong draws them; they cannot change what Soloist itself
  reports.

### Sidebar icons, 2 November 2026

- **Decision (the user):** a crowded sidebar swaps words for small icons,
  reused from the app where it has one and drawn in Lucide's line style
  where it does not. Playlists: the queue's list with a play button.
  Albums: the record the app uses for albums elsewhere. Artists: Lucide's
  singer's microphone. Podcasts: the lyrics microphone. By You: the person
  from listening activity. Orders: a 1 above a 2 (Library order, drawn), a
  clock (Recently played), a clock with a plus (Recently added), the letter A
  (Name, drawn), a paintbrush (Local custom order) and a wireless signal
  (Spotify custom order).
- **When (changed the same day, the user):** the kinds, the order and By You
  show their icon and name, and the icon alone in a sidebar narrower than
  300 points. The sidebar's default width is 320 points (it was 250), so
  names show by default. Home and Search share one row as icons below 480
  points of sidebar height.
- **Map toolbar:** Zoom in has a magnifying glass. Both "only" choices say
  Only selected, with a focus frame. Size by listening is now Time
  listened, with headphones. Tree and Circles show the view icons. The
  choices show icon and name where they fit on one line, and the icon alone
  where they would wrap (the user, 2 November 2026); the "Open folder:" and
  "Filters:" labels keep their words, which tell the two pairs apart.
- **Views:** list, grid, the map as circles and the map as a tree, side by
  side in the Library's header, one click each, with icons drawn from the
  user's sketches. They take the Library heading's room in a narrow sidebar;
  the heading shows in the default width. Below the room for all four the
  single Show as button opens them. The sidebar's map drops its own Tree and
  Circles chips; Home's map keeps them.

### Upstream 0.17.1, 4 November 2026

- **Merged** upstream's 0.16.0, 0.17.0 and 0.17.1 into mod 19: Windows
  Media Player skins with sandboxed scripts, the Spotifast Tall and Wide
  skins (which keep their names, as the built-in Winamp skin does), MilkDrop
  in skins and behind lyrics, Soloist's new setup and recovery, Connect and
  playlist fixes.
- **By You keeping folders:** upstream added its own version (#1143). The
  fork's, which already did this with folder counts and the map, is kept.
- **Vacuum** also covers what 0.16 and 0.17 added: a Windows Media Player
  skin's scripts are given the song and queue as Vacuum shows them, and its
  album art area the stand-in picture; an artist's monthly listeners hide
  like followers; an upcoming release's card and an upcoming album's play
  counts follow the album rules; Copy details copies what is shown; a table
  sorted by plays falls back to its own order while counts are hidden; and a
  playlist's description keeps its links only while Vacuum is off. The leak
  test checks the skin's view and an upcoming release.
- **Names:** upstream's new "Register Spotifast" wording and the Soloist
  messages say Sirensong. The catalogs were merged entry by entry from the
  base, fork and upstream versions, not from git's text hunks, which split
  entries.

### Pins and custom orders, 4 November 2026

- **Decision (the user):** one custom order the user arranges freely, which
  can hold anything at any depth, with pins only in Spotify's order, where
  Spotify's rules and its limit of four apply. An option, on by default,
  keeps the custom order in step with Spotify's, and another chooses what
  happens when both changed (Spotify wins, local wins, or ask, the default,
  showing the conflict). Built in rounds.
- **Round 1 (mod 20):** a pin read Spotify refuses (HTTP 403 for the shared
  sign-in) keeps the pins it last reported, instead of falling back to the
  local ones, which emptied the pinned group. Pins show only in Spotify
  custom order and, until the next round replaces it, Local custom order:
  Name, Recently played and Recently added sort pinned items with the rest,
  and offer no Pin to top.
- **Round 2 (mod 21):** Local custom order became **Sirensong custom
  order**, one tree per account in `settings.json` (`library_trees`,
  `crate::library_tree`) in the rootlist's own rows, so `crate::folders` edits and checks it
  unchanged. It holds any kind: playlists, albums, artists, podcasts, Liked
  Songs and Local Files (`spotifast:local-files`). It starts from Spotify's
  tree with Liked Songs and the pins on top, waiting for Spotify's tree
  unless an edit cannot wait; a tree made flat gives way to Spotify's
  folders until the listener changes it. A new save goes just below a
  leading Liked Songs, a kind seen first goes at the end, and an empty
  folder stays in sight. The sidebar edits
  whichever tree it shows (`App::shown_tree`): folder dialogs carry `local`,
  and `Action::EditLibraryTree` changes this computer only until round 3
  syncs it. A drag in a sorted view moves the row in this order and switches
  to it. Pins show only in Spotify's order. The flat `sidebar_order` is kept
  in settings, read only to start a tree when Spotify's is unknown. The map
  still follows Spotify's tree (round 4).
- **Round 3 (mod 22):** **Keep in step with Spotify** (`library_sync`, on
  by default) makes the tree's playlists and folders Spotify's too. Each
  tree keeps `base`, Spotify's tree when the two last agreed; comparing it
  with Spotify's tree and with the tree's projection (its folders and
  playlists, `library_tree::projection`) says which side changed. Only
  Spotify: `merge` puts Spotify's tree in and Sirensong's own rows back
  after the shared row they followed (a folder Spotify removed gives its
  own rows to its parent; one new here stays whole; a playlist Spotify no
  longer holds goes). Only here: `push_edits` sends folder edits row by
  row, skipping rows whose neighbours already match. Both: `library_conflicts` decides, and
  `ask` (the default) opens a dialog listing what changed on each side
  (`library_tree::changes`, the moved set from a longest rising run).
  An edit made with the setting on sends `push_edits` at once, but only
  while Spotify is unchanged since the two agreed, so an edit never answers
  a pending conflict. A tree from before Round 3 has no `base`: unedited, it
  follows Spotify's; edited, it counts as both changed. The conflict dialog
  opens only when no other dialog is, and sign-out closes it. Kept in step,
  Spotify's tree places its playlists, not the Library's save order. With it on,
  the first tree leaves Spotify's pins where Spotify puts them. A folder
  made here goes to Spotify empty of what only Sirensong arranges.
- **Round 4 (mod 23):** the map follows Sirensong custom order while the
  Library shows it: `sidebar::custom_map_rows` walks the custom tree whole,
  every folder open, any kind in place, unplaced rows last, with no kind
  branches. A drag on it can move any row (`row_of(node, custom)`), is
  checked against `App::shown_tree`, and goes through `tree_action`, so it
  edits the custom order and syncs as any other edit.

### Folder drops, map views and search, 4 November 2026 (mod 24)

- **Asked by the user.** A row let go over the middle half of a folder's row
  (or card) goes inside it (`sidebar::folder_drop`), in the tree shown:
  Sirensong custom order through `EditLibraryTree`, Spotify's through
  `EditFolders` once it can be changed. Between rows it still lands in the
  gap.
- The user's custom order was checked against Spotify's tree: its
  playlists and folders already matched, so the settings were left alone.
- Home's map and the Library's keep their own layout
  (`home.sidebar_map_layout`, falling back to `map_layout`);
  `same_map_layout` (off) shares one. `Action::SetMapLayout` names its side,
  and `App::map_layout(side)` reads it.
- One map at a time (`home.both_maps` off): `App::sidebar_map_shown` is
  false while Home shows its map, and the Library's map buttons wait.
- `PlayerBarVis::Both` draws the waveform over the spectrum, and joins the
  click cycle after Waveform.
- `search_default` (`all`) is the results a new search opens on: set when a
  search starts from none, or from a recent search or link, not while typing
  on.

### Map search, 5 November 2026 (mod 25)

- **Asked by the user.** With `home.map_search` (on), the Library's search
  box is drawn in the map's toolbar while a map is open (`App::map_shown`),
  and the sidebar's search button gives way; a search left typed shows in
  the sidebar again once the map closes.
- With `home.map_highlight` (on), the search no longer decides `listed`:
  `MapRow::matched` and `Node::matched` ring and name what it finds, and the
  view does not refit as you type. Off, it filters as before.

### Settings regrouped, 5 November 2026 (mod 26)

- **Visual scope approved by the user** (the regrouping and the jump bar, as
  proposed): 14 sections by task, Account, Playback (Soloist at its top),
  Sound, Library, Home and map, Search, Appearance, Visualizers (MilkDrop as
  a part), Mini player, Window and system, Vacuum, Network, Storage, About,
  with a button for each above them while nothing is searched.
- `settings::show` makes every section's text first, then moves rows with
  `take`, which leaves a row that never shows in the old array, so the old
  indices hold. A section's rows still match on its own title; Sound and
  Network keep matching on Equalizer and Proxy, so those words find them.
- The jump bar stores the title asked for (`SETTINGS_JUMP_ID`), and
  `section` scrolls its heading to the top when it draws it.
- "Suggestions", "Application" and "Playback on this computer" left the
  catalogs.
- Noticed, not changed: the Vacuum card draws wider than the others (its
  seed row's field and button do not wrap).

### Greyed-out settings and Both's colours, 5 November 2026 (mod 27)

- **Asked by the user.** `RowText::needs` holds why another setting leaves
  a row nothing to do; `row_body` draws such a row disabled at 0.6 opacity
  with the reason after its description (`needs_on`, `off_while`,
  `needs_choice`). Search still matches the row's own text. Rows hidden
  before now show greyed: When both changed, and Light and Dark mode theme;
  and greyed: Show version, Autoplay under Only what I ask for, One map at
  a time without the Home map, and Vacuum's choices while it is off. The
  built-in player's rows stay hidden under Soloist, which offers none of
  them (the Soloist tests hold that).
- With Both, the waveform takes `over_bars`: the hue opposite the bass
  bars', or the accent over grey bars, in the same brightness band.
  `--demo-show player-bar-both` shows it.
- **Changed at the user's request (mod 28):** the other way round. The line
  keeps the cover's colours, and the bars take `under_line`: each colour
  turned across the wheel, a grey turned into the accent.

### Vacuum card width, 11 November 2026 (mod 29)

- The seed row now reserves room for its field and button
  (`filtered_row_sized`, `SEED_FIELD_WIDTH`), so its text wraps before them
  and the Vacuum card no longer draws wider than the others.

### Add a playlist to another, 12 November 2026 (mod 30)

- **Asked by the user.** A playlist's menu (its page's **…**,
  and every menu built by `widgets::context_menu_items`) has **Add to
  playlist**, as in Spotify: `Action::AddPlaylistToPlaylist` queues an
  `App::playlist_copies` entry, and `keep_playlist_copies` (each frame)
  reads the source to its end, then adds all its songs through
  `request_playlist_add`, so duplicates still ask. The picker takes
  `widgets::Adding`, leaves the source playlist out, and offers New
  playlist only for songs in hand.

### Playlists keep their place, 12 November 2026 (mod 31)

- **Asked by the user.** A long playlist left and come back to opened near
  the top: while its rows were read again it was briefly short, and egui
  clamped the page's offset to fit. `App::page_offsets` keeps each
  playlist's and Liked Songs' offset for the session; on arrival
  `scroll_return` sets it again each frame until the page is long enough to
  show it (five seconds at most). A wheel, drag or key from the listener
  ends the return.

### Funnel section, 12 November 2026 (mod 32)

- **Asked by the user.** "Only what I ask for" left Home and map for a
  section of its own, **Funnel**, named for the Funnel projects, with a
  small link to the browser extension (`FUNNEL_EXTENSION_URL`) and a plain
  label for the Android app, which has no page yet. The jump bar lists it
  after Home and map.

### Search log, 12 November 2026 (mod 33)

- **Asked by the user.** `search_log` (off) keeps what each search showed in
  `crate::search_log`: one `Entry` per search run (a search typed on
  replaces its own entry, as the search history does), the newest
  `KEEP` = 1000, in `AppDirs::search_log_file` (`state/search-log.json`).
  It is read the first time it is needed and written whole through the
  app's `fastframe_file::Writer`, readable by its owner only: ten seconds
  after it last changed (`save_if_settled`, each frame) and wherever the
  play history is saved. Names are kept as Spotify gave them; anything
  showing them must pass them through Vacuum's gate.

### Search log button, 12 November 2026 (mod 34)

- **Asked by the user.** `search_log_button` (off) puts a **Search log**
  button on Home (`playlist_map::search_log_button`): in the map's toolbar
  on Home, or under the greeting without the map. It opens
  `Dialog::SearchLog { open, clearing }` (`dialogs::search_log`): the
  searches, one line each and drawn only where seen (`show_rows`), an open
  one's results as menu items that open them (`Action::OpenLink`), and
  **Clear search log**, which asks, then `Action::ClearSearchLog` forgets
  and writes at once. Every name shown passes `vacuum::gate::name`. The
  setting row greys out without Keep a search log. `--demo-show search-log`
  and `search-log-open` show it.

### Settings' section buttons stay put, 12 November 2026 (mod 35)

- **Asked by the user.** Once the page scrolls past them, the section
  buttons are drawn again in an `egui::Area` at the top of the page's view
  (`settings::jump_bar`), over the sections, with a line under them. The
  bar's height is kept (`SETTINGS_JUMP_HEIGHT_ID`) so `section` lands a
  section jumped to just below it.

### Settings in six categories, 12 November 2026 (mod 36)

- **Visual scope approved by the user** (the proposal of six category pages
  on a list beside them, with these names). `model::SettingsCategory`:
  Listening, Library & Home, Search, Look & feel, Privacy, System.
  `App::settings_category` holds the one shown for the session;
  `Action::SetSettingsCategory` changes it and opens it at its top. The
  list (`settings::category_list`) replaces the jump bar: a column beside
  the sections from `CATEGORY_LIST_WIDE` up, which stays at the top of the
  view as the page scrolls (an `egui::Area`, as the bar did), and a wrapping
  row above them in a narrow window. Each section draws only for its
  category, or for every one while searching, with `CategoryHeading`
  naming the category above its first match. Vacuum moved before System's
  sections. Opening the Client ID setup chooses Listening; the mini
  player's Choose a skin chooses Look & feel.
- **Privacy's Your history (mod 37):** the play history and Keep every play
  moved there from Storage (`take`), with the search log beside them: its
  size, read from the file, and **Clear search log**, which asks in the
  search log's window. It comes before Vacuum.
- **Apply in view (mod 38):** while a playback change waits, a copy of
  Apply and restart playback sits at the foot of the view (an
  `egui::Area`, pivoted at its bottom) whenever its own row is out of view.

### Turning the map, 16 November 2026 (mod 39)

- **Requested by the user:** a modifier and the wheel turn the map. Any of
  Ctrl, Alt, Shift or Command held turns it about the pointer instead of
  zooming; a trackpad's two-finger twist turns it too. `Camera::turn`
  holds the angle; `screen` turns every map point, so branches, drops and
  hovering follow, and names are laid out upright beside the turned point,
  reading outward along the turned branch. `fit` frames the turned map.
- The wheel's own events are read (`turning_scroll`), since egui turns
  Ctrl's wheel into a zoom and Shift's or Alt's into a sideways scroll
  before `smooth_scroll_delta`; `pinch_only` keeps a trackpad pinch's zoom
  apart from Ctrl's wheel. A wheel turned up turns the map clockwise.

### Both's second colour, 16 November 2026 (mod 40)

- **How the colours are picked:** `images::art_palette` shrinks the cover
  to 48 by 48, buckets its pixels by colour, weighs each toward vivid
  mid-tones (so black borders and white text lose), and merges buckets
  that cannot be told apart (hues within a twelfth of a turn, or two
  greys). The heaviest group is the accent: `theme::tint_from_art` brings
  its lightness to a background's and the player bar's fill blends it in.
  The next groups holding at least 6% join it, heaviest first, up to four.
  `player_bar::vis_colours` makes each vivid, hues before greys, inside the
  band of brightness the bar's words read against, and sweeps them from
  bass to treble.
- **Requested by the user:** Both's bars take the second colour found that
  way (`palette[1]`), and the line sweeps across the rest
  (`both_colours`). With one colour, or none from the art, the bars keep
  mod 28's `under_line`.

### Side panels side by side, 16 November 2026 (mod 41)

- **Requested by the user, on by default:** `Settings::stack_side_panels`
  lets the Queue, Lyrics and Listening activity panels stay open together;
  off, a toggle closes the others as before. `Settings::side_panels` keeps
  each panel's edge and order (`side_panel_places` fills in any missing,
  at the right). `ui::show` draws the open ones in that order, the first
  nearest the window's edge, through `side_panel_at`.
- The window's controls sit over the outermost right panel
  (`App::outer_right_panel`); the top bar reserves room for them only with
  no right panel open. The window's least width counts every open panel.
- **Moving:** `side_panel_grips` draws a grip in each panel's top margin;
  dragging it carries `MovingPanel`, `panel_landing` picks the edge by the
  window's half and the place by the other panels' middles, a line marks
  it, and the release sends `Action::PlaceSidePanel`. Not verified by
  hand in a running window yet; the tests cover the logic.
- Turning the setting off leaves the panels already open until one is
  toggled.
- **Fixed after mod 42:** the switch drew from `appearance_rows[20]`, a row
  already moved to Home and map, so it never showed; its own row is 22.
  `side_panels_side_by_side_is_in_look_and_feel` checks it shows.

### Compact when small, 16 November 2026 (mod 42)

- **Requested by the user:** Home and Search take one row with their names
  below `COMPACT_SIDEBAR` (760 points of sidebar), as icons below
  `SHORT_SIDEBAR` or where both names do not fit (`nav_names_fit`).
- The sidebar map's choices draw under the map (`toolbar` in two parts);
  the map leaves room for them by their height last frame. Home's map keeps
  them above, with its search box.
- A song row with a cover narrower than `COVERS_ONLY_BELOW` (150) shows
  the cover alone, which still carries play on hover (`columns`).

### Turning keys and lyrics size, 16 November 2026 (mod 43)

- **Requested by the user, replacing mod 39's any-modifier turning:**
  Shift and the wheel turn the map clockwise and Ctrl (Command on a Mac)
  counter-clockwise, by how far the wheel moved either way
  (`turning_scroll`); Alt alone leaves the wheel zooming. The map turns
  about its middle, and about the pointer with Alt held.
  `HomeSettings::map_turn_at_pointer` swaps the pivot and
  `map_turn_reversed` the directions, both off by default.
- Ctrl and the wheel, or a pinch, over the lyrics (panel or full screen)
  scale their words: `Settings::lyrics_scale`, kept within
  `LYRICS_SCALE` (0.6 to 2.5) through `Action::SetLyricsScale`.
- **Smoother (mod 44, requested by the user):** the wheel's turn is owed
  (`Camera::owed`, about `Camera::pivot`) and eased in at `TURN_EASE` per
  second, so a notch glides over about a fifth of a second instead of
  jumping; the total per notch is unchanged. A trackpad twist still
  follows the fingers directly.

### Turning, round three, 17 November 2026 (mod 45)

- **Requested by the user:** with Shift, scrolling down turns clockwise
  and up counter-clockwise; Ctrl the other way (`turning_scroll` now
  follows the wheel's sign; `map_turn_reversed` still swaps).
- The map turns about its centre node (the root, as drawn now), not the
  middle of the pane. Alt is a toggle by default: a press over the map
  switches to turning about the pointer and back, kept for the session in
  egui's temporary data for both maps; `HomeSettings::map_alt_hold` makes
  it work only while held. A dim note in the map's bottom-left corner says
  which ("Turns about the pointer" or "Turns about the center"); from
  round 120 it sits on the map's bar of view choices.
- **The Queue's column of covers:** the panel could not be dragged below
  `SIDE_PANEL_MIN_WIDTH` (280), so mod 42's covers-only rows (below 150)
  never showed there. It now narrows to `QUEUE_NARROWEST` (88); below
  `COVERS_ONLY_BELOW` it shows only its close button and faint rules in
  place of its headings.
- **Icon (mod 46, requested by the user):** the corner note became a small
  icon at the map's bottom right (`paint_pivot_icon`): a dot in a circle
  for the centre node, an outlined arrow pointer for the pointer. Its old
  words are its tooltip and its name for screen readers.

### Start in a folder, 18 November 2026 (mod 47)

- **Requested by the user, off by default:** `Settings::start_in_folder`
  and `start_folder` (a folder id) in Library & Home > Library, the folder
  chosen from a list indented by depth. `App::open_start_folder` runs at
  the top of each frame until the shown tree first has rows, then once:
  it opens the folder if the setting is on and `folder_span` still finds
  it, and otherwise leaves the Library at the top without a word.

### One line for Home and Search, 19 November 2026 (mod 48)

- **Requested by the user:** Home and Search always share one row
  (`nav_icon`), named where both names fit (`nav_names_fit`) and as icons
  otherwise; the old two-row layout and its height thresholds are gone.
- The Library header's icons are larger: `HEADER_ICON` 19 (was 16) and
  `VIEW_CELL` 28 (was 23). When the header has no room for the views and
  the heading together, the views take a line of their own under it
  (`views_below`) rather than folding into a menu; the menu is left only
  for a sidebar too narrow for the views at all.

### The relation graph, 19 November 2026 (mod 49)

- **Requested by the user:** `MapLayout::Graph`, shown as Relations on
  Home and in the Library's views. `relation_nodes` keeps the playlists in
  focus alone; `relations::layout` places them by stress majorization
  (SMACOF) toward `relations::distances`: the weakest relation one unit
  (six of the largest node's radii), a relation `k` times as strong `1/k`
  of that, and unrelated pairs `APART` (1.6) units. The start comes from
  each key, so the same library draws the same way; the most related
  playlist sits at the middle.
- Two measures (`RelationMode`, `HomeSettings::map_relation`): Absolute,
  the songs shared, and Relative, the average of shared/A and shared/B.
  Edges are drawn for every related pair, width and strength by their
  share of the strongest.
- Songs come from `ApiRequest::PlaylistSongs`, routed like
  `PlaylistSample` (session first), one page at a time through
  `relations::RelationSongs`, only while the graph is drawn; each read
  whole is kept for the run under its song count. A playlist that fails is
  left out for the run. Not kept on disk yet, so a large library is read
  again each run; the on-disk playlist caches are not used for it yet.
- With five views the narrowest sidebar's views went missing: the check for a line of their own measured the header's leftover width. It now measures the sidebar's (`line_width`).

### Vacuum's Hide popularity, 19 November 2026 (mod 50)

- **Changed at the user's request, departing from the extension:** with
  Vacuum on, popularity counts (plays, followers, saves, monthly
  listeners) and an artist's Popular songs now show, unless
  `VacuumSettings::hide_popularity` (Options too) is on; it is off by
  default. `gate::hide_counts` reads it, and stays true in a blanked game
  round, where a count would give the answer away. The artist page's
  Popular section and its counts check `hide_counts`, as album pages
  already did. Fans also like, Home's top artists and songs, and friends'
  activity stay hidden with Vacuum on: they are about whom you listen to.

### The same menu everywhere, 29 November 2026 (mod 51)

- **Requested by the user:** an audit of the item menus. Folders, Liked
  Songs, Local Files and the Library's rows already had what applies.
  The gap was Move to folder and Pin: only a Library row offered them, so
  a playlist's page More, and Home's and search's cards, did not.
  `context_menu_items` now goes through `menu_items_for`, which for an item
  `sidebar::in_library` finds (a playlist in the shown tree, an album,
  artist or show saved) adds `sidebar::library_row_items`, the same Move to
  folder and Pin block a row's menu uses; the Library's rows call
  `menu_items_for` without it and add their own, keyed by their ordering
  key. Songs have no folder to move to, so their menus are unchanged.

### Pickers with a search and the map, 29 November 2026 (mod 52)

- **Requested by the user:** Move to folder gets a search box over its
  folders, as Add to playlist had. Both submenus end in `picker_views`,
  whose icons open `ui::picker`, a window (`App::picker`,
  `model::Picker`) with the same search box, the choices as a list or on
  the map, and the views below: List, Tree, Circles, and Relations for
  playlists only (it places playlists alone, so there is no folder to
  move into).
- On the map, `playlist_map::pick` draws `draw_map` in a picking mode with
  its own view (`App::picker_map`): every node in view, what cannot be
  chosen dimmed, the search marking matches, and a click on one that can
  returning its `Kind`. Nothing on it opens, moves or takes songs.
  `Choices` (folder targets from `sidebar::folder_targets`, or
  `editable_playlists`) decides what can be chosen and the action, the
  same as the submenus'.

### Menu items to show or hide, 29 November 2026 (mod 53)

- **Requested by the user, starting with these three:** `Settings::
  menu_items` (`MenuItems`: `pin`, `radio`, `open_in_spotify`, all on by
  default) in Look & feel. `pin_menu` checks `pin`, so every Pin to top and
  Unpin follows it; the song, playlist, album and artist radio items check
  `radio`; every Open in Spotify, the pre-release card's included, checks
  `open_in_spotify`. More items can join `MenuItems` the same way.

### The search log kept whole, by query, 29 November 2026 (mod 54)

- **Requested by the user:** the log keeps every search (`KEEP` and its
  truncation are gone); a large log is still read once and written whole.
- The Search log window lists `search_log::groups`: one row a query,
  case and spacing aside, as last typed, with when it was last searched,
  how often (`Searches: {count}`) and how many results; opening it shows
  what all its searches found, each once, the newest search's first.
  `Dialog::SearchLog::open` is now a group's place in that list.

### Bigger nodes near the center, 29 November 2026 (mod 55)

- **Requested by the user, on by default:** `HomeSettings::
  map_bigger_near_centre`. `grow_near_centre` multiplies each node's radius
  but the root's by `1 + CENTRE_GROWTH * nearness`, where nearness is 1 for
  the Library's own rows and falls by a step for each level of folder,
  before the layout runs, so Tree's rings and Circles' packing make room.
  The picker's map follows it too.
- Not in Relations: its distances are the relations themselves, and
  larger nodes at its middle would hide the closest ones.

### Holding back when Spotify says no, 29 November 2026 (mod 56)

- **Requested by the user, after "dev mode quota exhausted" left nothing
  loading:** her Client ID is her own (`web_client_id`), so the quota is
  hers. Before, an exhausted quota failed each request but sent every next
  one anyway, and a 429's `Retry-After` was cut to 30 s.
- `ApiClient::hold` now holds a source's requests back: on
  `QUOTA_EXCEEDED` for the `Retry-After` Spotify gives, or `QUOTA_PAUSE`
  (an hour); on a 429 whose wait is over `LONG_WAIT` (a minute) for that
  wait, at most an hour. Held, each request fails at once with
  `QuotaExhausted` or `RateLimited` and nothing is sent. Shorter waits are
  slept through whole, by all requests together, as before but uncapped.
  `NetActivity::paused` tells the interface, whose `pause_banner` (between
  the audio key's and the slow app's) says until when.
- Measuring: `NetActivity::count` counts requests by source and endpoint
  (`endpoint_of` keeps only Spotify's own path words, every id `:id`), and
  every 15 minutes, and when the quota runs out, logs one line of counts.
  Next, once the numbers are in: fewer requests, starting with playback
  state from the built-in player instead of polling.

### Bigger nodes that show in Tree, 29 November 2026 (mod 57)

- **Reported by the user:** with Bigger nodes near the center on, Tree
  looked the same. In a deep Library the growth was nearly even (twice the
  size at the top, still 1.7 times three folders in), so the layout grew
  all over and fitting it to the view zoomed out by about as much.
  `grow_near_centre` now grows the Library's own rows by `CENTRE_GROWTH`
  (1.6, so 2.6 times) and each level further in by `CENTRE_FALLOFF` (0.3)
  of the level above: 1.48 times, then 1.14, then hardly at all. In the
  demo a top-level playlist shows 1.56 times larger in Tree than with the
  switch off, and 1.9 times in Circles; one in a folder about the same.
- Growing after the layout, into the room around each node, was tried
  first and dropped: the Library's own rows are packed close round the
  root, so they had little room, and growing whole piles only zoomed out.

### Full frame rate when unfocused, 29 November 2026 (mod 58)

- **Requested by the user, on by default:** the player bar's waveform and
  bars looked choppy while another window had focus, because the budget
  went to `Saver` and `visualiser_fps` halved. `Settings::
  full_rate_unfocused` makes `App::power_budget` count the window as
  focused. Hidden, minimised, locked and display-off still give
  `Background`, and the system saving energy still gives `Saver`. The
  budget drives only the visualizers' rate, so polling is unchanged.
- A row under Settings > Visualizers, after Frame rate.

### Asking before a large read, 29 November 2026 (mod 59)

- **Requested by the user:** say roughly how many Spotify requests
  something will use before it uses many, with a "don't ask again" box.
  Relations is the one read of the whole Library: `RelationSongs::cost`
  counts the playlists still unread and a request a page
  (`PLAYLIST_PAGE_SIZE`, at least one a playlist). From `HEAVY_READ` (40)
  requests the map pushes `Action::AskHeavyRead` instead of
  `WantRelationSongs`, and `Dialog::ConfirmHeavyRead` asks. Read them sets
  `relations_read_allowed` for the run, and with Don't ask again turns
  `Settings::ask_before_heavy_reads` off (a switch under Account, to turn
  it back on). Not now, or closing the dialog, sets
  `relations_read_declined`. The relation bar then offers Read songs...,
  which asks again.
- The dialog says these reads go through the player's own connection where
  they can and count against the Client ID's quota only where they fall
  back to the Web API. Nothing else reads the Library whole: library pages
  load as they always have.

### Fewer playback polls, 29 November 2026 (mod 60)

- **Fix 4, first cut, from the per-endpoint counts:** the first count, 96
  requests in the seven minutes before the quota ran out, had
  `/me/player/queue` 22 and `/me/player` 21 of the 52 on the personal app;
  shared `/me/playlists` 39 was the library read, on the shared grant. So
  playback polling was the largest personal spender.
- While the built-in player has a song (`built_in_player_has_song`), the
  playback poll is `LOCAL_POLL` (two minutes) and the open queue
  `QUEUE_POLL_LOCAL` (two minutes): the player's own state shows, Spotify
  pushes changes from other devices (`Event::RemoteChanged`), another device
  taking over stops the player, and the queue is read again on every song
  change anyway. Out of focus, playing elsewhere, the poll is at least
  `REMOTE_POLL_UNFOCUSED` (30 s) and the queue `QUEUE_POLL_UNFOCUSED` (60 s).
- Left for a full day of counts: the library read, per-song `/tracks/:id`
  and `/me/library/contains`, and keeping a quota hold across a restart
  (each restart spent requests finding the quota gone again).

### Holds kept across a restart, 29 November 2026 (mod 61)

- **Requested by the user, to keep the quota from running out:** each
  restart forgot the hold and spent requests finding the quota gone again
  (52 personal requests in seven minutes on one restart). `NetActivity::
  remembering_holds(dirs.quota_hold_file())` reads `quota-hold.json` in the
  state folder: each source's hold, as Unix seconds and whether for the
  quota. `ApiClient::held` falls back to it, `hold` writes it, and the
  banner shows a hold read back at start. An ended hold is dropped on
  reading.
- A new personal Client ID still inherits a running personal hold; signing
  in with another app during a hold is rare enough to leave.

### Playback checked by push while the built-in player plays, 29 November 2026 (mod 62)

- **Requested by the user, near-zero Web API in normal use:** `LOCAL_POLL`
  and `QUEUE_POLL_LOCAL` go from two minutes to half an hour. While the
  built-in player has a song, what shows is its own state; a cluster push
  that changes another device's playback (`EngineEvent::RemoteChanged`)
  still polls at once, and another device taking over stops the player.
  The half-hour poll only checks that pushes still arrive. The queue is
  still read on every song change; reading it from the player itself is
  next (see the quota plan).

### The queue from the built-in player, 29 November 2026 (mod 63)

- **Requested by the user, near-zero Web API in normal use:** the queue
  was the largest spender: a read on every song change, the periodic
  read, and up to `QUEUE_STALE_RETRIES` re-reads while the Web API lagged
  behind the player. `player::watch_queue` follows `Spirc::
  watch_player_state()` (the librespot fork's Connect state: `track` and
  `next_tracks`, songs and episodes only, the first `ENGINE_QUEUE_SHOWN`),
  reads their details in one batch with `session_reads::queue` (extended
  metadata over spclient, no quota) and sends `EngineEvent::Queue`. The
  app's `take_engine_queue` takes it as the queue while the built-in
  player has a song, superseding any Web API read in flight, and
  `refresh_queue` then asks nothing (`queue_from_engine`). With the player
  stopped or another device playing, the Web API queue is read as before.
- The like checks after a queue still go to the Web API; moving them to
  the session's collection is next in the quota plan.

### Library checks over the session, 29 November 2026 (mod 64)

- **Requested by the user, near-zero Web API in normal use:** whether a
  song, album or artist is in the library was asked of `/me/library/
  contains` on every song change and after every queue. `ApiRequest::
  Contains` of songs, albums and artists (`session_reads::
  can_check_library`) now goes to the session first:
  `session_reads::library_contains` asks `/collection/v2/contains` over
  spclient, as the pre-save check already did, with every item in one
  request a set (`collection` for songs and albums, `artist` for artists;
  `prerelease::contains_many_request` and `contains_many_response`). Any
  other kind, or a session that cannot answer, falls back to the Web API.

### Song details over the session, 29 November 2026 (mod 65)

- **Requested by the user, near-zero Web API in normal use:** a song's
  details (`ApiRequest::Track`, `/tracks/:id`) were read from the Web API
  on every song change not already in `track_cache`, and for recording
  candidates. They now come from the session first
  (`session_reads::one_track`, an extended-metadata read), with the ISRC
  now carried over from librespot's `external_ids`, because
  `recording_key` needs it. A song the session has no details for still
  asks the Web API. Keeping `track_cache` on disk is still to do.

### The playlist library over the session, 29 November 2026 (mod 66)

- **Requested by the user, near-zero Web API in normal use:** every start
  read the playlist library from the shared app's `/me/playlists`, 39
  pages of 50 for a library of about 1,950. `library_over_session` now
  sends `Operation::PlaylistLibrary` to the session's rootlist read
  (`session_reads::library`) whenever there is a session, not only while
  the shared app is unavailable; the shared app answers only when the
  session cannot.

### Bigger nodes, measured, 29 November 2026 (mod 67)

- **Reported by the user:** the map was still mostly empty, and the root
  was no larger than the second ring (it never grew while the rings did).
  Measured on the demo's `big-library` (358 nodes) at 1280x800, as node
  area over the drawn extent / over the map's region:
  Tree before 4.9% / 1.4%, root 7.6 px, folders 6.7, inner folders 5.0;
  after 14.3% / 3.5%, root 34 px > folders 15 > inner folders 8.4.
  Circles 58.6% / 18.6% before, 62.6% / 23.4% after.
- In Tree most nodes were drawn at the 2.5 px floor: the layout's rings
  and gaps, not the nodes, set its size, so growing everything before the
  layout only spread it. Now `grow_near_centre` grows by
  `CENTRE_GROWTH` 3.0 and `CENTRE_FALLOFF` 0.55 a level, folders a further
  `BRANCH_GROWTH` 2.0, then caps each ring below the largest of the ring
  inside it and lifts the root above the first ring, by `LEVEL_STEP` 1.2.
  After the layout, `fill_room` grows each pile of playlists, up to
  `PILE_GROWTH` 4.0, from its edge by its folder into the room around it,
  smaller than that folder and inside the map's outline so the view does
  not zoom out. Tested by `bigger_nodes_fill_a_large_tree_and_step_down_from_the_root`.

### Upstream 0.17.3, 29 November 2026 (mod 68)

- **Merged** upstream's 0.17.2 and 0.17.3 into mod 68: the heart's
  checklist of playlists with covers, updates that install at the next
  start with an **Update automatically** switch and package-manager
  commands, Soloist builds that roll back when they keep crashing and end
  with the app however it exits, realtime audio threads for Soloist on
  Linux, reloads after a network change or a refused audio key, a log kept
  under 10 MiB (`sirensong.log`, then `sirensong.1.log`), a skin read again
  when its file changes, Cmd+F selecting the query, the playing title
  linked to its album, Sonos without an id, and the Flatpak's sign-ins
  sealed with a Secret portal key.
- **Updates:** the fork keeps its update rows in Window and system rather
  than upstream's own Updates section; Download updates automatically is
  now Update automatically. Sirensong still installs no upstream release
  over itself, so the switch has nothing to install here; its text names
  Sirensong, as the update window's restart notes do.
- **The heart's checklist** is upstream's, on the fork's picker: Add to
  playlist and its Show in a window views, and adding a playlist to
  another, go through the same `playlist_picker_for`, with the checks only
  for the heart. The fork's `local_engine_starting` is upstream's
  `local_player_coming` under the fork's name, with upstream's Sonos arms
  in `start_play`.
- **Vacuum** covers what came in: the picker's covers are
  `Playlist::shown_image`, so with Vacuum on they are the stand-in
  pictures beside the stand-in names, and the mini player's new title field
  is the shown name. The leak test also draws the heart's checklist.
- **Names:** upstream's new text says Sirensong: the Soloist rollback
  toast, the update window's next-start note, the Update automatically
  detail, and the docs (Soloist, how it connects, the queue, settings and
  files). The download page, the website's home and the README's install
  table still describe upstream. The catalogs were merged entry by entry;
  the two entries upstream dropped with the old download switch left them.
  Liked Songs' URI goes through `link::liked_songs_uri` in the fork's pins
  and game too.

### Starting while Spotify holds requests back, 29 November 2026 (mod 69)

- **Reported by the user:** with mod 61's quota hold kept across a restart,
  the sign-in check (`/me`) was refused at start and retried forever, so the
  app stayed on Connecting. Now, while a hold is on, the check is not tried:
  the saved sign-in starts as the account it was verified as before
  (`verified-accounts.json` in the state folder, written on every verified
  sign-in; for a first start after upgrading, the account in the last
  session's `session.json`), sending nothing, so the app opens on what it
  kept, shows the quota banner and plays over the session. Once the hold
  ends it asks `/me` once and keeps the answer (the user: keep the splash,
  respect the hold, verify once after it).

### No Spotifast updates, 29 November 2026 (mod 70)

- **Requested by the user:** the top bar's update button offered upstream
  Spotifast's releases, which would replace Sirensong with plain Spotifast,
  and the daily check asked GitHub's `crmne/spotifast` (found in the
  privacy audit). `updates::OFFERS_UPDATES` is false: `updater()` makes no
  updater, `App::check_for_updates` sends nothing, the update badge never
  shows, and the update settings are hidden, as Android's already were.
  Sirensong is updated by installing a new build of the fork.

### Privacy round, 29 November 2026 (mod 71)

- **Requested by the user**, from the privacy audit: fewer things about the
  computer and the listener leave it, and nothing leaves it unasked for.
- **Artwork:** covers and avatars come over HTTPS from Spotify's image hosts
  (`scdn.co` and `spotifycdn.com`) only. `egress::artwork_url` upgrades
  `http://` for them and refuses every other address, Facebook's avatar hosts
  included, which show the placeholder. Vacuum's museum hosts
  (`museums::HOSTS`) and the hosts in your own list are let through for
  Vacuum alone, while its settings use them. Linux media controls get no
  other address to fetch either.
- **Egress list:** every shared client (`src/http.rs`) has a guard on its
  connector and a redirect policy from `src/egress.rs`: only the hosts the
  audit's table needs, LRCLIB while its setting is on, the museums while
  Vacuum shows their pictures, and this computer. reqwest gives a connector
  its target only through Debug, so the guard reads it there and refuses
  what it cannot read. The tests read every URL in `src` against lists in
  `src/egress.rs`: a new host fails them until it is put in one.
- **LRCLIB:** Lyrics from LRCLIB in Settings > Appearance
  (`lyrics_from_lrclib`, on by default) stops every request to it when off,
  a game timing a song by its lyrics included.
- **librespot-core**, copied into the repository with a patch to what the
  login says of itself, was part of this and is taken out again: see the
  next entry.
- **Update requests**, should any ever be made, say `Sirensong/`, not
  `Spotifast/`; Open in Spotify on a pre-release no longer says
  `spotifast_web=1`.
- Left alone: the shared `Sirensong/<version>` user agent, the Android and
  iOS client token (a real version is needed), the Connect device name.

### The login patch taken out, 30 November 2026 (mod 72)

- **Decided by the user:** mod 71's patch made the login say it was
  Spotify's own desktop client, which Sirensong is not and must not claim
  to be, and it carried librespot-core's source, which AGENTS.md rules out
  and CI refused. Both commits are reverted: librespot comes from the fork
  and says what it always said. With them go the fixed system details and,
  in the build scripts, the fixed build id. Nothing in the privacy round
  may change, hide or make more uniform how the app identifies itself to
  Spotify.
- The rest stays: covers from Spotify's image hosts over HTTPS, the egress
  guard, the LRCLIB switch, no `spotifast_web` marker, and the updater's
  user agent, which goes to GitHub if anywhere.
- **LRCLIB's note** said the lyrics panel. Full-screen lyrics and the
  guessing game, which times a song by its lyrics, ask it too, and the note
  now says so.

### Holding back only what was refused, 30 November 2026 (mod 70.1)

- **Reported by the user:** nothing could be played from a playlist's page.
  One refusal, of `/playlists/:id/items`, held back every request of the
  personal app (mods 56 and 61), a playlist's header among them, and without
  its header the copy on disk was never shown. Spotify counts its quota by
  groups of endpoints, and after the first logged refusal every other
  request was answered. A quota hold now covers the endpoint refused, for as
  long as Spotify said; one saved before holds named an endpoint is for
  `/playlists/:id/items`. A rate limit still holds everything of that app,
  now for its whole `Retry-After` (mod 56 cut a long one to an hour).
- While a playlist's songs or header are held, its saved copy shows. One
  that does not match the header, or has none to match, is marked, can be
  played but not edited, and is never saved again (`unconfirmed_copies`).

### Reads back under their own identity, 30 November 2026 (mod 73)

- **Decided by the user.** Mods 63 to 66 moved the queue, library checks,
  song details and the playlist library to the playback session, whose
  client ID is Spotify's own, to spend less of the listener's. They are
  reverted, code only: the reads go out as before, under the listener's app
  or, for the library, the shared one. Three of them had a public API, and
  What Spotify Lets a Client Do allows private reads only where there is
  none. No read moves to another identity because a quota ran out.
- **What had been wrong:** the quota was taken for one allowance, and what
  was sent most for what had spent it. Spotify counts groups of endpoints
  apart, and the only requests refused were for a playlist's songs. Mods 56
  and 61 held back everything for that one refusal. The hold is now the
  refused endpoint's (mod 70.1's fix, brought in here). Estimates of
  requests an hour in the entries for mods 60 to 66 counted only the
  personal app's, and their causes are superseded by this.
- **Less of what was refused:** an opened playlist's first page waits until
  its copy on disk is checked against the header, at most `FIRST_PAGE_WAIT`,
  and is not asked for when the copy is current. Relations takes a copy of
  the snapshot and count the library lists, asks for what it lacks, and
  saves what it reads (`receive_playlist_copy`, `keep_relation_rows`); its
  question no longer says its reads spend nothing.

### A switch for the session's reads, 30 November 2026 (mod 74)

- **Decided by the user:** read carefully under the listener's own app
  first, and keep what mods 63 to 66 did as a fallback they can choose. It
  is one setting, `more_session_reads`, off by default, in Settings >
  Account, which says that it uses Spotify's own app ID. `chosen_session_read`
  gates library checks, song details and the playlist library, and
  `player::watch_queue` and `take_engine_queue` the queue. Nothing else may
  turn it on, no refusal and no spent quota; a test reads the source for
  that. Mod 71's login patch is no part of it.

### Playlists sized by their ring, 30 November 2026 (on mod 70, not yet numbered)

- **Reported by the user:** in Tree, folders step down from the centre but
  playlists did not. `fill_room` (mod 67) grew each folder's playlists into
  whatever room was beside them, so a pile of hundreds on the second ring
  stayed at 3.9 px while one of a few on the fourth reached 6.6, and the
  Library's own playlists could never grow, since their pile surrounds the
  root, which counted as in the way. Removed. In Tree `grow_near_centre` now
  sizes a ring's playlists by that ring's folders (`PLAYLIST_SHARE`,
  `SHARE_FALLOFF`). In a library of that shape at 368 by 514: the first ring
  7.6 to 14.5 px, the second's smallest 3.9 to 5.2, nothing further out
  larger than anything nearer. Circles and Time listened keep their rule.

### Reading the queue less often, 30 November 2026 (mod 75)

- **Requested by the user, on by default:** `queue_refresh_spaced`. While
  the same playlist or album plays on the built-in player and the rows on
  show already have the song and what follows it, they move by themselves
  and Spotify is asked once in `queue_refresh_songs` (5) songs. A new
  source, shuffle, a queue edit, another device's push, or rows that do not
  know the song ask soon (`read_queue_after_song`).
- **Re-reads:** a queue answer that still names the song before was asked
  for again up to six times, 0.7 s apart. Now at most twice, after 2.5 and
  6 s for a song that only followed, 1.8 and 3.5 s for anything else: after
  something new is started the old rows stay until Spotify names it, so
  that is not made to wait as long.

### Relations and other people's playlists, 30 November 2026

- Relations reads other people's playlists over the session without song
  details. Those rows had no song at all, so such a playlist never shared
  anything with another, and since mod 73 they were also saved as its copy,
  which then opened to rows without songs. Rows read without details now
  name their song by URI (`session_reads::undetailed`), they are never
  saved as a copy (`keep_relation_rows`), and a copy whose last page has no
  songs is read again (`hollow`).

### Three choices for the session's reads, 30 November 2026 (mod 76)

- **Decided by the user:** Off (default), When Spotify refuses, Always.
  Mod 74's switch, on, reads as Always. The file keeps two booleans
  (`more_session_reads`, `session_reads_when_refused`), because a settings
  file an older version cannot parse loses every setting.
- **When Spotify refuses:** `moved_until` says whether a read moves: the app
  that answers it is held for that endpoint's quota (`quota_hold`), no rate
  limit runs, and the listener chose it. `refusable_path` lists the reads;
  the queue goes by `queue_allowed`. The hold itself is untouched, so the
  refused app still asks for nothing, and the first refused request is
  answered over the session once (`handle`).
- **Own playlists:** the app asks for songs only where no current copy is
  saved; while they would move, the wait for the copy and the header is
  longer (`FIRST_PAGE_WAIT_MOVED`), so a slow disk does not move a read.
- **Only the listener:** `set_more_reads` has one caller, its control; a test
  reads the source for that. The banner says when reads are moved, and the
  setting and what-spotify-allows.md say what this comes close to.

### Request counts that survive a restart, 30 November 2026 (mod 77)

- **Requested by the user:** the 15-minute counts also go to
  `request-counts.jsonl` (`api::counts`), one line for each quarter of an
  hour something was sent or played here, and one on quitting: requests by
  app and endpoint, what Spotify refused and its `Retry-After`, how long the
  built-in player played, and reads asked of the player's connection by
  kind. Times are UTC, IDs are left out, lines go after 60 days.
- The player's connection is counted by read, not by request, and only what
  pages, Relations and the queue ask of it. librespot's own traffic can't be
  counted; the file's first line says so.

### A top bar across the window, 30 November 2026 (mod 78)

- **Requested by the user:** the top bar spans all the panes, with Back and
  Forward in the top-left corner, then search, the buttons and the version;
  the Home and Search buttons are gone, from the sidebar and from the bar
  with the sidebar hidden. `topbar::panel` draws it before every other panel,
  in the panels' own colour, so the window's controls are always the bar's
  (`controls_reservation`) and no panel leaves room for them.
- **Added so Home stays a click away:** it heads the account menu. Ctrl+H
  still opens it.

### The lyrics panel's width and zoom keys, 30 November 2026 (mod 79)

- **Requested by the user:** more freedom over how thin or wide the lyrics
  panel is: 140 points to whatever the page leaves (`PANEL_WIDTH`). The page
  keeps `PAGE_MIN_WIDTH`, 360 points, instead of the top bar's least width,
  since mod 78's bar is over the panels; the window's minimum still holds
  the bar. Too narrow for its title, the panel keeps its buttons.
- **Requested by the user:** with the lyrics selected, the interface's zoom
  keys (Ctrl and +, - or 0) size the lyrics alone, as Ctrl and the wheel do.
  A press anywhere in the panel selects it, an outline shows it, and a press
  or the keyboard's focus elsewhere ends it (`select`). Full screen lyrics
  are always selected. The keys are consumed before egui's own zoom, which
  runs at the end of the pass.

### Jump buttons, 30 November 2026 (mod 80)

- **Requested by the user:** two buttons over the bottom corner of a long
  playlist, and Liked Songs, go to its top and its bottom. A list not read
  to its end reads the window at the end, not the pages between. Mod 85
  moved them.

### The mini player beside the main window, 30 November 2026 (mod 81)

- **Requested by the user:** `mini_player_beside`, off by default, opens the
  mini player in addition to the main window. It is an immediate viewport
  (`winamp::beside`) of the main window, which stays the app's window
  (`winamp_window` is off; `mini_shown` is either). Its closing, and what
  would close or hide its window, only closes it; with the main window
  closed to the tray it goes along and comes back with it.
- The main window has no see-through surface, so a skin that is no rectangle
  may show a background at its corners here.

### A playlist's place across restarts, 30 November 2026 (mod 82)

- **Requested by the user:** how far down each playlist, and Liked Songs, was
  last seen is written with the session (`page_offsets`) and taken up by the
  next start. Before, it was kept only while Sirensong ran: one left and come
  back to opened where it was, and a start opened at the top. The place is
  held until the songs are there (`songs_awaited`), and signing out forgets
  it.

### A playlist's sort menu, 30 November 2026 (mod 83)

- **Requested by the user:** "Reverse custom" as a sort option, for the
  playlist's own order seen last song first. Beside the filter, a menu
  (`playlist_sort_menu`) offers the playlist's own order, that order
  reversed, title, album, date added and duration, as the headings do; the
  # heading's click stays. A view only: nothing is written to Spotify.

### Keep on this computer, step 1, 30 November 2026 (mod 84)

- **Requested by the user:** artwork, lyrics and playlists' songs had no end
  on disk. `keep_level` gives them one: 60 days unused (Standard), 180
  (Keep more), or none (Everything), with Spotify's "temporarily" beside the
  choice. Settings > Storage shows how many copies went unused and their
  size, and nothing goes until **Delete them** is pressed once; from then on
  they go by themselves two minutes into a run. Another level asks again.
- **Unused** is by the file's own date, set when a cover or a playlist's copy
  is read (`keep::used`, once a day at most), and never from before the
  first run that knew of it (`keep_since`). Lyrics are not touched: their
  date is how old their answer is, which decides when it is asked again.
- **Saved from Spotify** shows the size of the rest and clears it. Audio and
  its limit, and the play history, are no part of this.

### The jump buttons in the page, 30 November 2026 (mod 85)

- **Requested by the user:** the button to the bottom is in the row above the
  songs, in the middle of the gap between the play, shuffle and more buttons
  and the sort menu and filter (`jump_down`); the one to the top is centred
  in a band below the last song (`jump_band`). They scroll with the page.
  Where the filter has its own line, the gap is the rest of the row.
- The band is the end of the song table, so what a page shows after its
  songs, such as recommendations, would come below it, and going to the
  bottom stops at the band (`list_end`). Sirensong shows no recommendations
  under a playlist today.

### Asking Spotify less while it pushes, 9 December 2026 (mod 86)

- **Requested by the user:** cut every request that does not change what is
  on screen. What plays comes from the player connection's pushes; the Web
  API is asked only when a push cannot answer.
- While pushes arrive (`pushes_live`), the playback poll is a safety check
  every ten minutes (`REMOTE_POLL_SAFETY`); a command is confirmed by its
  push or by one check (`remote_recheck_at`), not a ten-second burst; a
  song on another device is looked at ten seconds after its end only if no
  push told of the next (`REMOTE_SONG_END_GRACE_PUSHED`). Without pushes
  the old pace stands.
- A pause, resume, seek, shuffle or repeat on another device, with its song,
  collection and volume unchanged, is applied from the push
  (`RemotePlayback`, `apply_remote_push`) when that device and song are on
  show and no read is on its way; otherwise it polls as before. The pushed
  position is played on to the moment it is read (`ClusterPosition::at`),
  which compares this computer's clock with Spotify's.
- The queue is read when it comes on show, at the song count set in
  Settings (unchanged, mod 75), after anything done here, and when another
  device's songs coming next change (`RemoteQueue`). Its timer runs only
  without pushes and with no song in this computer's player
  (`queue_read_due`).
- Liked Songs: a refresh whose first page lines up with the rows held (at
  least `SPLICE_OVERLAP` in common, the total grown by exactly the new rows
  above) is spliced on instead of reading every page again.
- `request-counts.jsonl` gains `music_on_another_device`, yes or no per
  stretch, so the counts can be read against where music played.

### The map's choices when the cover folds, 9 December 2026 (mod 87)

- **Reported by the user:** with the Library's map in the sidebar, folding
  the large cover away made the map's choices under it slide down slowly.
- The map sized itself from how tall its choices drew the frame before,
  measured to the bottom of everything the pane had laid out, so it grew
  two points a frame until the choices met the bottom (about two and a
  half seconds). They are now measured by their own block, and the map
  takes its height in the first frame, folding or opening.
- `sidebar_map_choices_settle_at_once_when_the_cover_folds` checks it at
  600, 800 and 1080 points high: before, 420, 422, 424…; now in place at
  once, both ways.

### Notices and waiting marks for playlist changes, 10 December 2026 (mod 88)

- **Requested by the user:** a notice when a song is added to a playlist,
  as the official app shows, so an add is never left in doubt; and changes
  made here that Spotify has not confirmed yet shown at once, marked with a
  clock that clears when Spotify confirms (a setting, on by default).
- "Added to <playlist>" (or "Added N songs to <playlist>", "Removed from
  <playlist>") shows only once Spotify answers the write. A refusal or a
  lost write (quota, rate limit, connection, Spotify's own message) leaves
  a notice that stays until dismissed, with the reason, and Retry for adds.
  Retry sends the same add again; nothing is sent by itself.
- Notices: at most four, as before, but a new one now pushes out the oldest
  passing notice instead of being dropped; failure notices are never
  pushed out.
- Settings > Library & Home > Library > "Show changes waiting for
  Spotify" (on). Added songs
  appear at once with a clock before the name; the playlist's row in the
  sidebar and its header show the clock while any change to it waits. The
  clock clears on the write's own answer, without reading the playlist
  again. A refused add stays in place marked with a warning (its reason on
  hover) until Retry or Dismiss; Dismiss takes the rows away.
- Adds to a playlist not fully read put their rows in place while its
  songs are checked for duplicates; if duplicates turn up, the rows are
  taken back and the usual question is asked. A playlist read again while
  an add waits keeps the song shown at the end until Spotify's own row
  arrives.
- Removals and moves still change the rows at once, as before; the
  playlist shows the clock until Spotify answers. A refused removal or move
  reads the playlist again, as before, and leaves a notice (Dismiss only).
- With the setting off, rows behave as in mod 87; the notices stay.
- The local copy of a playlist is not saved while one of its changes waits
  or was refused.
- No new requests: every write still sends exactly what it did; each now
  carries an id so its answer finds its rows and notice.

### Playing on after a restart, 10 December 2026 (mod 88)

- **Requested by the user:** when the app restarts while a song plays on
  this computer, it comes back playing, at the same song and place. Before,
  it came back paused there (mod 82). The session now notes when this
  computer was last seen playing (`last_playing_at`); a start within ten
  minutes of that plays the remembered song from its place once the player
  is ready. A paused song stays paused, and so does a start later than
  that, such as the next day's or one at sign-in, as before.
- It gives way: nothing resumes when music already plays here or on another
  device, or when a song was picked before the player was ready, and it
  happens once per start. Signing out forgets it. Sessions saved before the
  field read as paused. No new requests: the resume is the same load a press
  of Play makes.

### Main catches up with the rounds, 13 December 2026

- Rounds 74 to 90 were built on a branch of their own and merged into main
  (1ae62cf3) once round 90 was installed and its full suite passed on a
  quiet machine. The merged files are round 90's exactly. Main's one commit
  of its own was already in the rounds as dba7bb8f, refined since by
  dfb432fd; where the two differed, the rounds' version stands.
- A draft of the test `a_library_playlists_page_menu_offers_move_to_folder_and_pin`,
  left uncommitted in main's checkout since 4 December, was saved as a
  patch outside the repository before main moved. It still applies to
  89ef0b5c. The same test landed as e4f70e35.

### Keep on this computer, steps 2 and 3, 13 December 2026 (rounds 91 and 92)

- **Requested by the user:** "something that's requested once, never has to
  be requested again". With Keep more or Everything, `kept.rs` keeps song
  details, likes, and the headers of album, artist and podcast pages in one
  append-only file per account under the cache's `kept` folder, filled only
  by answers Sirensong already gets. Keep more asks again after 30 days;
  Everything only after Refresh. Standard opens no file.
- An album is kept with the songs its answer carries. An artist's top songs,
  albums and related artists, and a podcast's episodes, change, so they are
  asked each time. A page's own Refresh lets its kept header go.
- Playlists (header on open or only on Refresh) wait for the user's choice.

### The request counter, 13 December 2026 (round 93)

- **Requested by the user:** a request counter in the interface, off by
  default, as a percentage or a percentage on a bar, "of my quota window".
  Spotify publishes no number, so 100% is learned: how many requests were
  sent in the latest quarter hour (a line of `request-counts.jsonl`) in which
  Spotify refused one, read at start and updated when one is refused. Until a
  refusal is on record it shows a plain count. This reading of "quota window"
  is for the user to confirm.
- Settings > Appearance > Request counter: Off, Percent, Bar. It sits at the
  end of the top bar beside the versions and gives way with them. It only
  shows: nothing is sent, held or read differently.

### Review fixes, 13 December 2026 (round 94)

Read-only reviews of rounds 91 to 93 found these; each has a test.

- **Request counter:** a refused request is counted together with its
  refusal, so a quarter hour ending between the two no longer makes the 100%
  one. A refusal line now says how many had been sent by then (`sent`), and
  that is the 100% at start too, as it is live; older lines count their whole
  stretch, and a line that gives nothing is looked past. The first request
  after a quiet quarter hour is counted in the new one, not shown as 0.
- **Keep, clear and sign out:** the store is closed when cleared on the way
  out and stays closed until the account changes, so answers that land before
  the sign-out finishes don't write the file again.
- **Keep, one file at a time:** reading, writing, clearing and tidying any
  store file hold one lock, so flipping the level or account quickly can't
  run two threads in one file (a read cutting a half-written record, two
  tidies sharing a temporary file).
- **Keep, answers wake the app:** while the store loads or has answers to
  hand on, the logic runs again within 30 ms instead of waiting for input.
- **Keep, clock ahead:** a Refresh stored while the clock ran ahead counts
  from now when read, so what is kept after it isn't stale for days.
- **Keep, a page's Refresh:** letting a page header go is a record in the
  file (older versions skip it), so it holds while the file loads and after
  a restart. A like answered from the store inside the replay no longer
  ends the replay early.
- As designed, not changed: under Everything nothing kept is dropped for
  age. Signing out while the library-conflict dialog is open closes it, as
  before.

### Already in, and the waveform seek bar, 15 December 2026 (round 95)

- **Requested by the user:** in Add to playlist, the playlists that already
  hold the song listed first, as Spotify does. They lead the list under
  "Already in", with a line before the rest, in the right-click menus and
  the heart's checklist alike. Only what Sirensong already knows is used:
  songs added here this run, an open playlist page, the relation map's
  songs while its count matches, and the copies on disk, read when the menu
  opens and trusted only for the account, snapshot and song count the
  library lists now. A copy that is only a first part can say a song is
  there but never that it is not. Nothing is asked of Spotify, so a
  playlist never opened here stays in the main list.
- **Requested by the user:** a seek bar like SoundCloud's, drawn as the
  song's waveform. Settings > Appearance > Visualizers > Waveform seek bar,
  off by default. Spotify gives no song's sound ahead of playing it, so the
  waveform is recorded while the song plays here (before the equalizer),
  ten bars a second, each with its loudness and its low, middle and high
  sound. It is kept in `cache/waveforms`, one small file per song named by a
  hash of its address, joined with what was kept before, so a song shows
  whole once it has played through, and a part skipped fills in later.
  Bars are coloured from red where bass leads to blue where it is bright;
  what has played is full, what is to come faint, what was never heard a
  thin line. Pointer, keys and screen readers seek as on the thin bar.
  Off, nothing is listened to and nothing new is kept. Songs playing on
  another device show only what was kept from playing them here.
- The waveforms belong to no account, so they stay after sign-out, as the
  audio, artwork and lyrics caches do. Clear saved leaves them, since they
  are made here, not read from Spotify. Those unused for the Storage
  setting's time go with the unused artwork and lyrics. They say no more
  about what was played than the audio cache already does.
- Not in this round: local files could be read ahead and drawn whole before
  they play.
- Seen while testing, not changed: a submenu too tall for the window can
  move to the menu's other side when a filter shrinks it; the "Already in"
  line makes the playlist submenu a little taller.

### Changes shown everywhere at once, 16 December 2026 (round 96)

A rename showed on the playlist page only after Spotify answered and the header was read again, and in the sidebar only after the whole library list was read again. Now a change to a playlist's name, description or public flag is written into the library list and the page as soon as it is saved, so the sidebar, the map, Add to playlist, Home, the queue's "playing from" line and the edit dialog all show it at once. It is kept over reads that lag behind Spotify for ten minutes after Spotify takes it, and nothing is read again on success. With "show pending sync" on (the default) the playlist carries the clock in the sidebar and the "Saving to Spotify" line on its page until Spotify answers; a refusal stays marked with its reason, with Retry and Dismiss, and Dismiss puts the old details back. With it off, a refusal puts them back at once.

Following a playlist adds it to the library list at once, marked until Spotify answers; unfollowing takes it out at once. Removing a saved album, podcast, episode or followed artist takes it out of its list at once; a refusal reads that list again. Saving one still shows after its list is read again, and a new playlist still waits for Spotify, which gives it its id.

### Folder colours on the map, 16 December 2026 (round 97)

Folders on the map are coloured now, in place of their nodes. In the tree, each folder is a tinted band from the root out past everything it holds, with its name in its colour and a small dot where its node was; in circles, its circle takes the tint. The colours start from the open folder: each folder in it, and one more share for what lies loose there, takes an even part of the rainbow, and each folder's part is shared out again among the folders inside it, so a folder and what it holds stay in the same family of colours. What lies loose where the colours start is drawn in white on a dark theme and black on a light one; what lies loose deeper down takes its folder's colour, as a ring. The kinds' own branches (Playlists, Albums and the rest) take no share. Clicking a band, or a folder's name, opens the folder; clicking a band of the open folder goes up one; a double-click still shows everything. "Colors from the top of the Library" (off by default) keeps the colours fixed from the Library's root, whatever is open, and "Folder colors in the Library" (on by default) puts the same colours on folder rows and cards in the sidebar. "Folders in color on the map" turns the whole thing off.

Ctrl and the mouse wheel over the lyrics moved the size several steps for one notch (12 to 48 points); now each notch is a tenth, and a pinch follows the fingers.

### Starker folder colours, 16 December 2026 (round 98)

Each folder's band in the tree reached only from just inside it to just past what it held, so a folder deep down was a small box round its playlists, and the bands were see-through, so those inside others mixed with them; folder names had a coloured outline too. Now each band is solid and runs from just inside its folder out to the edge of the map, the bands of folders inside it lying over it, with a thin gap of the map's own colour between them, like the rings of a colour wheel; the names have no outline. The first folders share the whole colour wheel at full strength; each level down is a little deeper in tone, and every other folder beside another a shade darker, so neighbours stand apart even where their colours are near. A folder in the tree had also kept a dot where its branches meet, large near the root, which read as the node it was meant to replace; now nothing is drawn there, not on hover either, only a ring while something is dropped on it. A test reads the circles each frame paints and fails if one sits on a folder with the colours on.

### Folder contents in order, 16 December 2026 (round 99)

What a folder held was packed round the end of its branch, and with the folder's own node gone a folder holding both playlists and folders left a hole where it had been. Now the tree lays what a folder holds out in a line from the centre outward, in the Library's sort order, with a long line folded into lines side by side; rows across the slice (Grid) and the old packing (Packed) are the other two choices. What lies loose beside folders gets a branch of its own, with no name or node, optionally shorter. The coloured backgrounds behind folders are now a switch of their own, on by default. The sort shows in the map's bar while the tree uses it. Laid out like this, the loose playlists reached far enough that the view fitted to them took in what the Library's filters leave out. So what the filters leave out now waits on the way out, as what lies outside an open folder already did, and the turning test now lists only what the filters keep.

Still open: whether the line of loose playlists should start nearer the centre or run beside the folders; whether folder contents should keep the larger size that loose playlists get near the centre; and how the Grid should look against her library.

### A grid that follows the slice, 16 December 2026 (round 100)

The Grid laid a folder's playlists in a square block facing out along its branch, so in a wide slice the block floated in the middle of it, apart from the slice's edges and from the blocks beside it. Now each row is an arc across the folder's whole slice at its own distance from the centre. Each row holds as many as its arc has room for, with a name's width each, so the rows hold more as the slice widens outward. The playlists are shared among the rows by that room, so every row is as full as the others and reaches both edges. Before the slices are shared out, the folder still asks only for a square block's first row, so the grid takes no more of the circle than before, and no more rows.

### The queue panel follows play, 16 December 2026 (round 101)

The queue panel has a third choice, Both, beside Queue and Recent: the playing song in the middle, what comes next above it and what played below it. Each choice now runs the way play does. In Queue the playing song sits at the bottom with what comes next above it, the next song just above the playing one and the furthest at the top; the panel opens scrolled to the bottom and stays there as songs come and go. In Recent the playing song sits on top with what played below it, newest first. In Both, the queue reads the same way as in Queue and the history the same way as in Recent, with the playing song between them, and the panel opens with it in the middle. A new setting under Appearance, Queue the other way up, turns all three over: Queue reads downward from the playing song, Recent upward to it, and Both has what played above and what comes next below. Dropping a song into Playing next lands it where the line shows either way up. The Queue page in the main view is unchanged.

Open for the user:

- Both centres the playing song when it opens, when the song changes and when it is turned over; in between it scrolls freely and does not pull back. It could instead keep the song in the middle while scrolling, or come back to it after a pause.
- The Queue page in the main view still reads downward. It could follow the same setting.
- Recent now shows the playing song too, as the queue does. When it is also the newest play it can show twice.
- Turned over, Recent loads older plays at its top. Scrolled up near it, more load by themselves, as at the bottom before.

### Names, 21 December 2026 (round 102)

The version beside Spotifast's had said mod 88 since that round. It is now the round's number, and a test fails unless it matches the newest round in these notes, so each round needs its section here and its number in `FORK_VERSION`.

A Spotify Connect name kept from Spotifast, such as Desk Spotifast, becomes Desk Sirensong the first time the settings load. Before, only the plain name Spotifast changed, and only when the folders were brought over. It happens once: a name typed after that stays as typed. The Connect device id comes from the name, so Spotify sees the renamed device as a new one.

### Long folders fill their slices, 21 December 2026 (round 103)

Round 100 made only the Grid follow the slice. Line, which is what the map comes with, still folded a long folder into parallel lines, so it ran outward as a straight-sided block with the slice empty on both sides. Now a folder of more than eight playlists goes in rows across its whole slice in Line too: arcs from edge to edge, each further out holding more, in the Library's order from the centre out. Line asks for a narrower slice than Grid, so its folders reach further out in more, shorter rows; eight or fewer stay in one line. It is the Line setting itself that changed, so a saved choice of Line gets it as well. A test lays out folders of 100 and 200 with the settings as they come and as saved with Line, and fails if the rows leave the slices' width empty; `--demo-show playlist-map,long-folders` shows such a library.

### Every pane moves, and stays as it was left, 21 December 2026 (round 104)

The Library is a side panel like the Queue, Lyrics and Listening activity: it has the same grip at its top, and is dragged to the other side of the window or beside another panel, as rows, cards or the map. Its place is kept with theirs in `side_panels`; a file from before stands it at the left edge, where it was. The page itself stays in the middle and takes what room is left. Which panels are open is kept with the session, for all of them rather than the Queue alone; the Library's own was already a setting. Two repairs came with it: a closed panel no longer shifts where a dragged one lands, and a panel nearer the window's edge leaves the ones inside it their least width. The sign-in screen's setup steps go under the sign-in in a window too narrow for both, and four messages that still named Spotifast name Sirensong. Dialogs are never wider than the window, and unit tests can no longer open a browser. For the phone build: a note comes before the playback sign-in, and the sign-in's last step waits for a network. The lint check passes without MilkDrop too.

### Two pages side by side, 21 December 2026 (round 105)

The Library's pane can hold a page in place of the Library, as the middle can hold the map: a playlist, album, artist, podcast, radio, Liked Songs, or any other list, opened from its right-click menu. `App` keeps one page's state in its own fields, as before (its history, its scroll, its list's end); the other pane's is a `PageView`, and the two change places while the Library's pane is drawn or acts, so every page draws there unchanged. What a page there asks to open is wrapped in `InLibraryPane` and opens there. Pages that keep their state for the window (Home, Search, Queue, Settings, the game) stay in the middle. Home's map in the middle opens what is clicked in the pane while that holds a page, as the Library's rows open in the middle. The page is kept with the session. Ids that name a page or its filter carry the pane, so the same playlist can be in both.

### Folder colours that end, and a box for the rest, 21 December 2026 (round 106)

- **Requested by the user:** "Option to not have colored boex extend outward forever and instead have them just contain all the nodes within". Folder colors end with the folder (`map_folder_fit`, off) ends each band in the tree past the furthest thing its folder holds, its name counted, each folder a little further out than those inside it, and closes its outline. Where a name counts follows the node's size on screen, so a band does not jump while the map is zoomed.
- **Requested by the user:** a white or black box, by theme, round what is in no folder. Only the outlines and the branch were in that colour before; nothing was ever filled. A box behind what is in no folder (`map_loose_box`, off) draws it behind that branch, lightly filled with a strong edge, and names on it take the theme's text colour. It ends where the folders' colours do.

### Panels move wherever they are let go, 21 December 2026 (round 107)

A side panel dragged by its grip and let go over the Queue, the Queue's button or a node of the map stayed where it was: those take whatever is dropped on them, keep it if it is a song and lose it if not, and they run before the grips do. The grips now remember the panel carried in the frame before, so it moves wherever it is let go. Escape still ends the drag with nothing moved. A test drags the Library onto the Queue with a pointer.

### One kind of pane, 21 December 2026 (round 108)

Installed at once at the user's word: from now on a tested round is installed and its choices listed, not held for an answer.

- **The page in the middle moves.** It has a grip like the panels', shown while any is open. The middle has no place of its own: it takes the room the panels leave, so dragging it past a panel puts that panel on the other edge, beside the page, and the order on screen stays (`page_landing`). Nothing new is saved.
- **The middle can show the Library**, as rows, cards or the map (`Page::Library`), and the Library's pane then holds the page that was in the middle, or is not drawn when that page belongs to the middle, like Home. The Library is in one place at a time. Click its grip and choose Swap with the middle page; the button at the top right of the Library puts it back. What is opened in it opens in the pane beside it.
- An older version reading a session with the Library in the middle opens Home.
- To do before it is installed: the button's name in the languages.

### The version as v109, the waveform seek bar on and redrawn, and the page kept on restart, 21 December 2026 (round 109)

- **The version reads `v109`.** `FORK_VERSION` is now `v` and the round, and that is all the window title, the title bar's version and the sign-in page show. Spotifast's version, which Sirensong is built on, shows beside it only in Settings, under About: "Sirensong v109 (Spotifast 0.17.3)". The test that holds the version to the newest round here reads the new form.
- **The waveform seek bar is on by default.** Settings saved while it was off by default get it switched on once, at the first load (`offer_the_waveform_seek_bar`, kept in `waveform_seek_offered`); a person who turns it off after that keeps it off, as the device name's one-time change already did.
- **The waveform seek bar shows a song's loud and quiet parts.** It drew each bar from the loudest sample in its tenth of a second, against the song's loudest; a mastered song peaks near full scale almost all the way through, so it stood as a row of equal blocks. One kept wave, read as numbers only, had half its bars above 88% and a tenth above 99%. Bars now stand as tall as the sound in their three bands, in decibels, from the song's own quiet end (a twentieth of the way up from its quietest, leaving out silence more than 60 dB down, as an intro or a fade) to its loudest, over at least 12 dB; the same wave now spreads from 32% to 90%. Colours stretch the same way, from the song's bassiest sound to its brightest, so a song no longer comes out one pale green, and they are a little stronger. The kept files are read as before: nothing is recorded again (`waveform::Scale`).
- **What isn't heard yet is the thin bar's track.** The rest of a song heard for the first time, or a gap left by a seek, was a dotted line of one-pixel dashes; it is now the thin seek bar's own track, unbroken, so it reads as the bar still to come.
- **The seek bar grows with the window.** It was held to 620 points; it now takes the middle of the player bar, less room for the times either side, however wide the window is.
- **A veil behind the waveform over a visualizer.** With a spectrum or waveform moving behind the player bar, a rounded veil of the bar's own colour, at 70%, sits behind the waveform seek bar, so the two do not run together. There was no such setting before.
- **The page you left reopens, Settings and the Queue too.** A restart on Settings or the Queue page opened Home instead, from upstream's first commit. With Home's playlist map on and Both maps off, Home's map hides the Library's own, so the Library pane fell back to its list: after an update made from Settings the layout looked changed though nothing saved had. Both pages now reopen like any other. A new test writes a layout as round 108 saved it, starts the app twice from those files on each of Settings, the Queue and Liked Songs, and checks the page, the Library's map, the open panels, their places and every width come back the same.
- **A Copy button beside the Client ID** in Settings, Account, under Spotify registration, copies the saved Client ID.

### Sirensong's own releases, and a choice of when updates install, 22 December 2026 (round 110)

- **Sirensong has a release version: `0.<round>.<patch>`.** This round is 0.110.0, shown as `v110` (a patch would show as `v110.1`). `sirensong --version` prints it, because the updater checks a download by asking it for its version (`updates::VERSION`). `Cargo.toml` keeps Spotifast's 0.17.3, which Sirensong still reports to Spotify as before. A test holds the release version to the round.
- **Updates come from Sirensong's own releases, once they are signed.** The update check, the downloads, the release notes and the Source code button now point at this repository, not Spotifast's, and the Linux file names are Sirensong's. Every release is checked against the update key built into the app (`assets/update-public-key.hex`). Until the release key is made, that file holds a placeholder of zeros, and while it does the app never checks for, downloads or offers an update (`OFFERS_UPDATES`). Settings says so: "Updates start once Sirensong's releases are signed."
- **Install updates: right away, between songs, when paused, or off.** The old on and off switch is now a choice of four (`update_when`). A downloaded update installs right away; at the end of a song, when the next one starts or the music pauses; or after the music has been paused or stopped for ten seconds, which is the default. It never installs while a dialog is open. Off downloads nothing by itself. Settings saved with the switch off read as Off.
- **An Update button under About.** Once an update is downloaded, Settings, About shows "Update to v111" beside the version, which installs it now. The update notice and dialog name Sirensong and the round ("Update Sirensong", "v110 → v111").
- **A release workflow for Sirensong.** A `v0.<round>.<patch>` tag builds the Windows app, checks that the tag, `--version` and the round agree, and makes a zip that runs from any folder and a Windows Installer package. The package has its own identity, so it never upgrades or removes an installed Spotifast, and it leaves spotify: links to whatever opens them now (`Links=no`, a new switch in `spotifast.wxs`). The last job writes `checksums.txt` and signs it with the update key, kept as a secret of the `release` environment; `packaging/sign-checksums.sh` refuses the placeholder key and a key whose public half is not the one in the app, and checks the signature with the app's key alone. Spotifast's Linux, macOS, Flatpak, website and package publishing jobs no longer run on a tag. The phone app joins the release later.

### A song tapped with no device plays on the one chosen next, and a tidier device list, 22 December 2026 (round 111)

- **A song tapped with no device waits for one.** With nothing playing anywhere, tapping a song opened the device list and asked for a device, and once one was chosen the song had to be tapped again. The device chosen next now plays it, with its playlist or album, and playback moves there (`play_awaiting_device`). The song is forgotten when the list closes, by Escape too, when the list is opened or closed by hand, when another song is tapped, and after two minutes, so it never starts later by surprise.
- **The device list reads itself again on coming back.** Back in Sirensong with the device list open, it is read again at once and five seconds later, so a player opened meanwhile, such as Spotify opened from the list, joins it without a refresh.
- **Doubtful devices go last.** A restricted device, and a second device with the same name as another (often an old player still listed), go after the rest, in their own order. The device playing now is never moved.
- **On the phone**, the row for a phone not set up to play reads "This phone (not set up)", and the device list has an **Open Spotify** button for when Spotify's own app is asleep and missing from the list. The message asking for a device is translated now, like the rest.

### The version nearest the middle of the top bar, 22 December 2026 (round 112)

- **The version comes first on the right.** With Show version on, the version (and the request counter, which goes with it) now starts the top bar's right-hand group, nearest the middle: left of the mini player button and of any badge, instead of after the account picture at the far end. An update badge sits beside it. Everything else keeps its order. As the bar narrows, or the interface zoom grows, the version still goes before any button does.

### A new player bar, 22 December 2026 (round 113)

- **The play buttons sit at the left, beside the song.** Shuffle, previous, play, next and repeat now start the bar, then the song, then the seek bar across the middle, then the volume and device at the right end. **Play buttons** in Settings, Visualizers, puts them at the right end instead, on their own.
- **Raised buttons that press in.** The bar's buttons are rounded squares standing on a darker lip. Shuffle, repeat, mute and the device button, and the title bar's pane buttons, sit pressed in while on, in the accent colour with a dot under the icon, so on and off differ by more than colour. Play is filled with the accent colour.
- **A taller bar you can size.** The bar is 112 points tall, up from 88. Drag its top edge to make it anywhere from 72 to 320 points, never more than a third of the window; a double click puts it back.
- **The waveform takes the bar's height.** The waveform seek bar stands in the bar's middle: since round 162 two thirds of its height, with a sixth clear above and below, and a third of the room across unless Full-width waveform is on (before that, all but 12 points of its height), mirrored about its middle, in the visualizers' colours from the cover (the first where it is bass, the last where it is bright), with the playhead always shown. **Waveform in rainbow colors** brings back the warm-to-cool colours. Heights follow the song's average loudness, smoothed and stretched to its own quietest and loudest parts, so sections a few decibels apart stand apart even in a song loud all the way through.
- **Lyrics, Queue and Listening activity moved to the title bar**, left of the mini player button. A narrow title bar moves them into the account menu, Listening activity first. Full screen lyrics stays in the lyrics pane's header. On a phone they stay in the player bar.
- **In a narrow window** the volume slider goes first, then the song's words, which go over the seek bar beside the times, leaving its cover and heart.
- **The device list opens beside the button that opened it**: under the title bar's "Playing on…" badge, above the player bar's device button, wherever the play buttons sit, opening away from the nearest window edges.
- **The map's box of what is in no folder is a wedge like the folders'.** It starts on the ring they start on, sits against its neighbours as they sit against each other, has its edge all the way round, holds all it shows, and is named "In no folder".

### Saved waveforms come back, 23 December 2026 (round 114)

- **A song heard before shows its whole shape at once.** Its kept waveform now loads, and stays, as soon as it starts: after the app is opened again, after a skip or a seek, on repeat, and when you skip straight back to a song before its copy is written.
- **From any album.** The same song on a single, an album or a compilation shows the shape heard on any of them, when their lengths agree.
- **Kept as it plays.** The playing song's waveform is kept every 20 seconds, so closing the app in a way it never hears of, as an update does, loses little.
- **Kept until you clear them.** Waveforms no longer expire after weeks unused. At about 10 KB a song, at most 200 MB is kept; past that, the longest unused go first. **Clear waveforms** in Settings, Visualizers, under Saved waveforms, deletes them all.

### The waveform in your theme's colours, 23 December 2026 (round 115)

- **The waveform seek bar keeps to your theme.** It is drawn in the theme's accent colour, deeper where the song is bass and lighter where it is bright, whatever the cover; before, it took the cover's colours. The song's own colours will come with a mode of their own. Rainbow colours stay as they were.

### The volume triangle, 23 December 2026 (round 116)

- **The volume is a triangle on a computer's bar**, rising to the right and filled in the accent as far as the volume goes, as drawn. Pressing or clicking it changes nothing; dragging moves the volume from where it was by as far as the pointer goes, settling on tens of percent (64 % stays until you reach 70 %), or on any percent with Shift held. The wheel still moves it by 5 %, the arrow keys by 1 %, and screen readers see the same "Volume (%)" slider. In a narrow window it gives way first, as the slider did. A phone's bar keeps its thin slider.

### The volume's percent box, and clicks that set it, 23 December 2026 (round 117)

- **A percent box beside the volume** shows it and takes any whole percent typed into it, kept on Enter or on leaving the box and dropped on Escape; the wheel over it moves the volume by 5 %. In a narrow window the triangle gives way and the box stays. Settings > Visualizers > Volume percent box, on by default.
- **A click on the triangle sets the volume where it lands**, to the nearest ten; a drag still moves it from where it was. Snapping is now a setting, Snap the volume to tens, on by default; off, a click or drag gives any percent. Shift gives any percent either way.

### Lyrics in a window of their own, 23 December 2026 (round 118)

- **A pop-out button** beside Full screen lyrics, at the top of the lyrics panel, moves the lyrics into a window of their own, which can be moved, sized and kept beside anything. The panel closes meanwhile. The window shows the lyrics as the panel does, with Follow; the zoom keys size its words, and the playback keys work there too.
- **Its panel button** puts the lyrics back in the side panel. Closing the window, the lyrics key (L) or the Lyrics tile closes them, as they would close the panel. The window opens again where it was left, and is open again after a restart if it was open at the end.

### The player bar in the song's colours, 23 December 2026 (round 119)

- **A setting, Player bar in the song's colors**, under Settings > Visualizers and off by default, gives the bar's buttons, waveform and volume the playing cover's colour in place of the theme's accent. The colour is the cover's strongest with a hue, made lighter on a dark bar or deeper on a light one until it stands out at least 3 to 1, and what is drawn on it is black or white, whichever reads better. A cover of greys, or Vacuum, leaves the theme's. It works whether or not Color from album art is on.
- **A phone's Settings no longer shows** Snap the volume to tens or Volume percent box, which only a computer's triangle uses.

### The map's turn indicator on its bar, 23 December 2026 (round 120)

- **What the map turns about** (the centre node, or the pointer with Alt) now shows at the right-hand end of the map's bar of view choices, as a button-sized chip in the bar's own colours, in place of a faint mark in the map's corner. In the Library pane it is on the bar under the map; on Home, on the bar above it. A picker's map, which has no bar, keeps it in its corner, drawn the same way.

### One plain file per device, 23 December 2026 (round 121)

- **Windows releases are one file, `Sirensong-windows-x64.exe`,** in place of the installer. At its first start it writes two small notes beside itself: `sirensong-portable.txt`, which lets fastframe-update replace it in place, and our own `sirensong-plain.txt`, which keeps its settings and sign-in in the per-user folders, where an installed copy keeps them. So it shares one running instance and one set of settings with an installed copy, and cleaning out Downloads loses only the exe. It writes them only when nothing else is beside it: the zip's portable copy, an installer's copy and a folder with `sirensong-data` stay as they were. Our note is written first, so a start cut short between the two never leaves the marker alone, which would move the settings beside the exe.
- **The zip stays, under the name the updater fixes** (`sirensong-v<version>-x86_64-pc-windows-msvc.zip`), as the file updates download; unpacked by hand it is the portable copy it always was. The msi is no longer built; copies installed from one keep their installer marker. The phone's file is `Sirensong-android-arm64.apk`, and the release notes open with which one you need.
- **Updates are on:** the release key's public half is built in. An update installs only a round newer than the one running (the check, the swap and the install at start all hold to it, and a test pins it), and tests and demo builds never ask GitHub.
- **In our own words:** a copy whose folder can't be written, a helper that can't be set up beside it, and an update put back after a restart now say which folder and what to do, in every language.

### Playback setup that holds on a phone, 25 December 2026 (round 124)

- **An approval for playback is kept the moment it arrives,** before the player has connected. On a phone the app is often frozen in the background while the player connects, so the connect used to run out of time, the approval was dropped with it, and Play opened the browser setup again. Now the approval stays, and the account is still checked when the player connects: one that turns out to belong to another account is dropped and forgotten as before.
- **A connect that failed is tried again when the app is back in front** (the window has focus again, or the phone app is reopened), and nothing new starts if nothing failed. A connect still running when the app comes back may have been frozen past its deadline: if it then fails, it is tried again at once, still shown as connecting. Coming back starts at most one connect in 20 seconds, and those never lengthen the wait for the next background try. A failure that has nothing to do with the approval shows its own error, in place of the setup prompt.
- **A network speaker is never handed the browser's approval:** its account has not been checked yet, and it is only a short-lived token. Speakers get the grant Spotify gives the player once it has connected, as before.
- **The approval stops working within the hour, and its end is kept beside it** (in `playback-approval-ends.json` in the state folder, which holds only that time). One found past its end, or within a minute of it, or whose end is unknown, is forgotten before it is tried, so Play opens the browser at once instead of failing first. The grant Spotify gives the player once it connects has no such end and replaces it.
- **An approval for another account is marked revoked before it is deleted,** so a delete that fails, or that the phone never lets run, cannot bring it back at the next start.

### The phone's panes in a new order, set in Settings, 25 December 2026 (round 127)

- **Left to right the panes are** listening activity, devices, menu 1 (the page, where the app opens), menu 2 (the Library), lyrics and the queue. The row of dots is a row of the panes' icons, the open one marked, and the pane buttons leave the player bar.
- **The devices list is a pane of its own,** inset like the activity pane. While it is the pane on screen the list stays on show and is read once on arrival, so a song tapped with no device plays on the device picked next. This phone's own row says "(this phone)".
- **Settings > Look > Panes** lists the panes in their order, then the hidden ones: arrows move a pane, a switch shows or hides it, and menu 1 always shows. A hidden pane is offered nowhere; with the devices pane hidden, the devices list opens over the panes as on a computer. Each pane keeps its scroll and state when the order changes, and a pane is left by swiping, so the queue, lyrics and activity panes have no close button on a phone.
- **With round 124's playback setup and its review fixes:** this is the phone build that follows round 126.

### Sirensong's own icon on the desktop, 25 December 2026 (round 129)

- **The icon is Sirensong's own:** a green head with spiral eyes and a smile in purple headphones, on a dark rounded tile, in place of the green disc with the play triangle. Its two drawings live in `packaging/icon` (the full one above 32 pixels, and from 32 down a small one with a heavier band and plainer eyes), the same drawing the phone's icons are made from.
- **The exe's `.ico` has every size** from 16 to 256, each from the drawing made for it, written by `packaging/icon/windows_ico.py`. The window and the taskbar take theirs from the exe, so Windows picks the size for its scale instead of shrinking one picture.
- **The tray, the window on other systems and the logo in the app** draw the same files as the app runs, at the size asked for. The tray's White and Black settings, and the macOS menu bar, show the head and headphones in one colour with the eyes and smile cut out.

### A full copy of a playlist, kept, 25 December 2026 (round 130)

- **A whole copy on disk stays until a newer one is whole.** A playlist that changed on Spotify used to have its whole saved copy replaced by the first page of the new list, so a long list was kept as 50 songs until it was scrolled to the end again. Now the first pages of the newer list are not saved over a whole copy; the newer list takes its place once all of it has been read. The cache writer refuses it too, so nothing else can replace a whole copy with part of one.
- **Songs added to a list saved whole are read without the rest.** The saved songs show at once, without the last saved page, which is read again: if its songs are still where they were, only the pages after it are read. If they moved, the list is read again from the top, and the old copy stays meanwhile.
- **Keep a full copy**, in a playlist's ⋯ menu under Refresh, keeps that playlist whole on this computer. Its songs are read to the end in the background, one request at a time with three seconds between them. Nothing is read while another request is out, while Spotify holds requests back, or over a metered connection, such as a phone's mobile data. A list read whole is read again once the library lists it changed. The log says how many songs were saved, and after how many reads.
- **Not on the phone yet.** Android doesn't tell the app when a connection is metered, so the phone build has no Keep a full copy item and never runs the reader, until it can wait for Wi-Fi.

### The buttons beside the search field, 26 December 2026 (round 131)

- **The devices tile is in the top bar**, after the lyrics, queue and listening activity tiles, and the player bar's is gone. It opens the devices list under it, with room to show the list rather than a row or two. When the bar is short of room the devices tile stays longest; in a narrow window, where the player bar holds the pane tiles, it stays there with them.
- **The top bar's buttons follow the search field** on the left: the tiles, the mini player, the visualiser, Settings and the account, then the spinner, the badges and the version. The rest of the bar is empty and still moves the window.

### Transcripts made on this computer, 27 December 2026 (round 153)

- **Word-timed transcripts made on this computer for local songs are read from their own folder**, `transcripts` beside `settings.json`, never beside the songs: `<file name>.<bytes>.lyrics.json`, for instance `song.mp3.4823904.lyrics.json`, in the format of round 151. The size in the name means another file with the same name, or this one changed, finds nothing.
- **The listener's own lyrics still come first**: a `.lyrics.json` or `.lrc` file beside the song, then timed lyrics in its tags. A transcript made here comes next, before lyrics in its tags with no times, which come last.
- **A line marked `"sure": "no"`** keeps its words and its time but fills as a whole, with no word times. `"yes"` and `"some"` fill word by word. Keys the reader doesn't know, such as `source` or a word's `prob`, are passed over.
- Code: `paths::AppDirs::transcripts_dir`, `local_tags::{lyrics_with, transcript_name}`; `lyrics::from_word_json` reads `sure`.
- **A pause is saved within moments.** Before, the saved session went on saying the song was playing until the next save, so if the app ended without a goodbye in the ten minutes after a pause (a crash, a forced close), the next start played the song by itself. A normal close, an update's included, already saved the pause; now an abrupt end does too. Code: `App::saved_as_playing`.

### A paused window stays still, 27 December 2026 (round 154)

- **The lyrics of a song restored paused from the last run are asked for.** Opened with the Lyrics panel showing, a paused app said "Loading…" there for good: nothing asked for that song's lyrics, since only a song change asks, and the panel's spinner drew 25 frames a second, behind a game too. The panel now asks for whatever lyrics it shows that nobody asked for, which also covers a change of lyrics source. Code: `App::ask_for_shown_lyrics`.
- **A spinner turns once a second while its window is out of focus**, not 30 times. A test now checks that a paused window out of focus asks for a frame a second at most, whatever is waiting: the library, Home, an update check, the engine, a song restored from the last run, or Spotify having said "too many requests". Code: `theme::SPINNER_UNFOCUSED_FRAME`.
- **`sirensong frame-rate` names the places in the source that asked for the most frames** in the last three seconds (up to four, each counted once a frame), and how many frames asked for the next one at once: `src/ui/lyrics.rs:480 x74, …; 0 of 74 frames asked at once`, or nothing when no frame was asked for. A "Loading…" row is named by the list it is in. A window that draws when it should be still says why, without anything on screen being read. It found the lyrics above. Code: `power::RepaintWhy`.

### The phone's Now Playing sheet, 27 December 2026 (round 155)

- **On a phone, tapping the cover or the song's title opens a full-screen Now Playing sheet**: a large cover, the title (to its album) and artists, the heart, the seek bar, bigger transport buttons, and tiles for devices, the sleep timer, lyrics and the queue. Back, the chevron or a swipe down closes it. The desktop is unchanged; the player bar's pieces are shared with the sheet. Code: `ui::phone::now_playing`.
- **Swiping the sheet down no longer freezes the app**: the swipe's distance is read before the context's data is locked, not inside the lock. A test drives a real swipe through egui and fails, rather than hangs, if it comes back: `swiping_the_sheet_down_closes_it_without_freezing`.

### The Colors page and palettes, 29 December 2026 (round 173)

- **Settings has a Colors category**, after Look, with a palette icon; Settings' search finds its two sections. Code: `SettingsCategory::Colors`, `ui::colours`.
- **Folders and playlists** lists every folder and playlist of the Library in its order, what closed folders hold too, indented a step for each folder they lie in, in a box that scrolls past about eleven rows. Each row has a box to tick, its name, a swatch of the color the map draws it in (pressed, round 170's panel opens beside it), its own code (`#E85AB4`) or **Automatic**, and a **⋯** menu with **Color…** and, when it has its own, **Automatic**. Albums, artists, podcasts, Liked Songs and Local Files are left out, as on the map. Code: `colours::{rows, items}`, `playlist_map::row_colours`.
- **Several at once**: with one or more ticked, a bar shows **Selected: {count}**, **Color selected…** (the panel, titled the same, giving the one color it chooses to them all), **Automatic** and **Clear selection**. Each change from that panel, or the bar's Automatic, is one step for Undo; changes from one opening of the panel join one step. Code: `item_colour::open_several`, `Action::SetColours`, `App::set_colours`, `UndoStep::Colours`.
- **Palettes**: a card each for the saved palettes (the one in use outlined, **{name} (in use)**), then **Sunset** and **Sea glass**, built in, whose five colors go in turn to what lies in no folder (what is inside follows its folder), and **Automatic (the rainbow)**, which takes every color of its own away. A card shows up to six of its colors. Pressing one switches to it: the colors there are now go first into the palette in use, or, with none in use, into a new one called **Mine** (Mine 2, …), unless a saved palette or a built-in one holds them already; then the card's colors take their place, with **Now in use: {name}** and an Undo button. One Undo takes the switch back, the palette in use included. While a saved palette is in use, changes to the colors are what it holds the next time a switch keeps them. Code: `App::{use_palette, keep_colours_in_palette, apply_colours_step}`, `Action::UsePalette`, `PaletteChoice`.
- **Save as new palette** asks for a name (**Palette {number}** offered), saves the colors there are now under it, and puts it in use. A saved card's **⋯** has **Rename**, **Export this palette…** and **Delete**, which asks **Delete?** first; deleting the palette in use leaves the colors as they are and nothing in use. Names are trimmed, at most 60 characters, and kept apart with a number.
- **Import a file…** adds a palette, under a name of its own, without using it: **Palette added: {name}**. A file is `{"sirensong_palette":1,"name":…,"colours":{"folder:…":"#RRGGBB"}}`; it is refused, with a plain reason, when bigger than 256 KB, not a palette, with a name over 60 characters, over 5000 colors, a key other than `folder:` or `spotify:playlist:`, or a color other than six hex digits. Keys of what this Library doesn't hold are kept. Export writes the same, pretty. Import and Export are not on a phone. Only the dialog's plain error goes to the log. Code: `colours::{read_palette_file, palette_file, FileError}`, `Backend::{choose_palette_file, save_palette_file}`, `Event::{PaletteFileRead, PaletteFileSaved}`.
- **Settings**: `colour_palettes` (name and colors) and `colour_palette_in_use`; older settings files read as none. Code: `settings::SavedPalette`.
- Not done: the names of light and dark on the map's line.
- Strings: the category, the sections and their search text, the bar, the cards, the built-in names, the notices, the dialogs' titles and the six reasons a file is refused, in all 16 languages.
- Tests: `the_colors_page_lists_folders_and_playlists_and_colors_several_at_once`, `palettes_switch_keeping_every_color_and_undo_as_one_step`, `a_palette_file_is_checked_before_it_is_added`, `a_palette_file_reads_back_as_it_was_written`, `palette_names_are_kept_apart_and_cleaned`, `colour_palettes_round_trip_and_older_settings_have_none`.
- **Fixes after review**: Undo and Redo of a palette switch go back to whole palettes: the palette in use first keeps the colors there are now, as a switch does, then the other one's own colors take their place (or, if it is gone, the colors the step held); Color… never rewrites a switch's step, so changes after a switch stay in the palette they were made in (`ColoursStep::switch`, `App::keep_colours_in_use`). A saved palette has a number (`SavedPalette::id`, filled in on load where missing or repeated), and the palette in use, steps, Rename, Delete and Export go by it, so a rename never makes another palette the one in use; Undo to a palette since deleted leaves none in use. A press with nothing in use records none, though a saved palette holds the same colors. The page colors as from the top of the Library, whatever folder the Library has open, and lists all of it, whatever the Library's filter (`sidebar::map_rows_matching`). Its rows are built again only when a color changes or half a second on (`colours::page_rows`); what is ticked is a set, and a card's colors are found by their rows' places. Names stay within 60 characters with their number. The panel coloring several at once closes when the ticks change, one of them is gone, or the page is left; leaving the page, or a switch, forgets the ticks and a name being typed; Escape with ticks unticks them, before it ends paint mode (`colours::escape_ticks`). On a phone the Palettes section's text says nothing of files. Test: `undoing_a_palette_switch_keeps_each_palette_whole`, and more in the two above.

### Folders and playlists colored by paint mode, 29 December 2026 (round 172)

- **A brush on the Library's bar, Paint colors, turns paint mode on** for that pane (pressed again, it ends it); not on a phone. A bar along the pane's foot then holds **Paint**, ten swatches (the recent colors first, then a fixed set, which keep their places while painting), the paint color's hex code, **More colors…** (round 170's panel, titled **Paint color**, to choose any color), **Automatic**, **Painted: {count}** once something is, and **Done**. The rows or the map stand above it. Code: `item_colour::{brush_button, paint_bar, Paint}`, `Action::{SetPaint, SetPaintColour, PaintItem}`.
- **A press on a folder or a playlist gives it the paint color**, in the Library's list and grid and on the map in the Library (a node or a folder's band); pressed again with the same color, it goes back to its automatic color, and **Automatic** paints that. While painting, a press opens, enters, plays, selects and drags nothing, the chevrons and covers' play buttons included, and the map's double press doesn't fit it; right-click menus still work. The pointer is a hand and the tip says **Paint**. The paint color joins the recent colors once it paints something. While painting, the Library shows the colors even with **Folder colors in the Library** off. Code: `item_colour::{paint_key, paint_hover}`, `App::painting`.
- **Each pane has its own paint mode**; Done, the brush or Escape ends the one in use (a color panel that is open takes the first Escape). Paint mode is not kept with the settings; the colors it gives are, in round 170's `item_colours`.
- **Each press is one step for Undo and Redo** (Ctrl+Z, Ctrl+Y, the Library's buttons): the steps are now either a change to the Library or a change of color (`UndoStep::{Library, Colour}`), in one list of 50. A color step changes only the settings, with **Undone** or **Redone** as for the Library's. A change to the Library that can't be undone, or a Library that changed underneath, ends the Library's steps; the color steps stay.
- Strings: the brush, the bar's labels, the tip and the panel's title, in all 16 languages.
- Test: `paint_mode_colors_folders_and_playlists_press_by_press`.
- **Fixes after review**: More colors… changes the paint color as its square, hue bar or hex code change, but puts only the color it closes on onto the bar, not each one passed on the way (`Action::KeepPaintColour`, `Paint::keep`). A press drops an older notice's Undo, which would now take back the press. Escape ends paint mode only when it is for nothing else: not in a text box (egui lets go of the focus as Escape comes in, so the frame before counts), a menu, the update window, with songs picked, or in another window than the main one (`keys::escape_paint`, run before `keys::handle`). A pane that stops showing the Library (Swap, a page in pane 2, pane 1 going to another page) ends its paint mode, so it doesn't come back with the Library later (`App::end_hidden_paint`), and Escape only ends a shown one. A row dragged from another pane lands neither in nor between the rows of a pane that paints. Color… on an item drops the paint presses on it that Undo would take back, or Redo make again, over it. A held Escape's repeats don't end paint mode; only a fresh press does. **Painted: {count}** counts what was given a color since paint mode came on and has it still, so a press back to automatic or an Undo lowers it (`Paint::painted_count`). Tests: `paint_mode_puts_one_color_on_its_bar_and_keeps_to_its_pane`, `paint_presses_are_undo_steps_of_their_own`.

### American spelling on screen, 29 December 2026 (round 171)

- **The on-screen English is American, except "grey"**: color, colors, colored (**Color**, **Color from album art**, **Customize colors**, **Main color**, **Folders in color on the map**, **Colors from the top of the Library**, **Folder colors in the Library**, **Folder colors behind the map**, **Folder colors end with the folder**, **Waveform in rainbow colors**, **Player bar in the song's colors**), center, centers, centered (**Bigger nodes near the center**, **Turns about the center**), **Favor**, **Visualization**, visualizer (**MilkDrop visualizer**) and **Spectrum analyzer**, with the settings' descriptions to match. Changed in the source, the template and every catalog alike; the translations are untouched and no placeholder changed. Contexts (`shuffle favour`, `visualiser`), code, settings names, log messages and demo data keep their spelling.
- The notes and guides that quote these labels quote the new ones.

### Folders and playlists in a colour of their own, 29 December 2026 (round 170)

- **Color… on a folder's or a playlist's menu** opens a panel beside its row (in the Library, on the map's node or band, on a phone after a long press), kept inside the window: a square for saturation and brightness, a hue bar, the colour's hex code to type, copy or paste, up to eight recent colours, **Back to automatic** and **Done**. The colour shows as it changes; Esc, Done or a press outside closes the panel and keeps it, and puts it first among the recent colours. A folder has it even when the tree can't change (signed out, or playback not set up here), as the only item then; playlists have it, albums, artists, podcasts, Liked Songs and Local Files don't. Code: `ui::item_colour`, `Action::{SetItemColour, ClearItemColour, RememberColour}`.
- **A folder's own colour takes the place of its share of the rainbow**: the folders beside it keep theirs, its playlists take the colour itself and the folders inside it shades of it, a step darker each level (lighter where darker would no longer read), unless they have colours of their own. A playlist's own colour beats its folder's. With the map's colours starting at an open folder, or not across the whole Library, what lies outside them is drawn as before. Code: `Tint::Own`, `tints_with`, `own_shade`, `own_colour` in `playlist_map`.
- **The Library follows**: a folder's bar, icon and grid cover take its own colour, and a playlist with its own colour gets the same 3 px bar, in the list and on its grid card; with **Folder colors in the Library** off, none show. The sidebar's colour cache now also changes with the colours chosen. Code: `folder_colours` in `playlist_map`, `sidebar`.
- **Settings**: `item_colours` (folder `folder:{id}` or playlist URI to `#RRGGBB`) and `recent_colours` (newest first, at most 8, no repeats); older settings files read as none. Code: `settings::remember_colour`.
- Strings: the menu item, the panel's title, its labels and the names screen readers hear, in all 16 languages.
- Tests: `a_folders_own_colour_replaces_its_tint_and_what_it_holds_follows_in_shades`, `a_playlists_own_colour_beats_its_folders`, `colour_is_offered_for_folders_and_playlists_and_opens_beside_them`, `a_long_press_on_a_folders_band_opens_its_menu_on_a_phone` (now also opens the panel inside a phone's screen), `item_colours_and_recent_colours_round_trip`, `recent_colours_are_capped_at_eight_with_no_duplicates`.
- **Fixes after review**: the new on-screen English is American (**Color…**, **Color of {name}**, **Recent color {color}**, contexts `color` and `colors`; code and settings names keep their spelling). A panel left open where nothing draws it (signed out, Soloist's first steps, the immersive visualizer) closes as Escape would, and Escape goes to the rest of the window unless the panel was drawn this frame or the last (`item_colour::shown`). Paste and the hex field take `#RGB` and codes without `#`, and let go of an 8-digit code's alpha; a paste counts only in the frame after Paste is pressed. A folder's band says so to the menu (`band`) rather than by its height. Opening the panel over another closes that one first, into Recent. Colors that start at an open folder with a color of its own follow it, its folders in shades, as they do below it. Tests: `colours_read_short_long_and_with_alpha_let_go`, `the_colour_panel_pastes_short_codes_and_closes_where_it_is_not_drawn`, `colours_starting_at_a_folder_of_its_own_colour_follow_it`.

### Previous and Next keep their place in Sirensong's shuffle, 29 December 2026 (round 169)

- **Previous and Next are counted one press at a time.** Each Next or Previous sent to this computer's player waits in a short line (`steps_sent`), and each new song takes the oldest: two quick Previouses step back two songs, Previous then Next ends where it started, and playing the song before by going forward no longer counts as a step back. A Previous that only restarts the song, or a fresh play, leaves nothing waiting. A Previous from another device (over Connect) is read from where the song sits in the order. Presses that end in one song change leave nothing behind once the song settles, and a replay of the same song takes no press. Code: `note_step_sent`, `note_played_here`.
- **Songs queued by hand stay with the order after quick Nexts.** A new song takes only its own entry, and the skipped ones before it, off `hand_consumed`, so a second queued song still counts as queued by hand.
- **Repeat All goes round from the order's first song.** `OwnShuffle::Playing` keeps the whole order; at the last song, when a fresh order cannot be made, the order goes in again behind the playing song, 500 at a time for long ones, instead of the engine wrapping into the songs played before. Turning Repeat All on at the last song does the same, and turning it off again there takes the round back off, so playback stops after the song. Code: `own_order_round_again`, `own_order_round_off`.
- Tests: `a_forward_play_of_the_song_before_goes_on_the_way_back`, `two_quick_nexts_onto_songs_queued_by_hand_keep_the_own_order`, `repeat_all_without_a_new_order_goes_round_from_the_orders_start`, `previous_twice_takes_two_songs_off_the_way_back`, `previous_then_a_quick_next_end_where_they_started`, `next_then_previous_before_the_song_arrives_end_where_they_started`, `previous_from_another_device_steps_back_in_an_own_order`, `a_restarting_previous_is_no_step_back`, `a_fresh_play_drops_the_steps_sent`, `repeat_all_goes_round_a_long_order_from_its_first_song`, `repeat_all_turned_on_at_the_last_song_goes_round_again`, `repeat_off_at_the_last_song_takes_the_round_back_off`, `several_nexts_with_one_song_change_leave_no_step_behind`, `a_replay_of_the_same_song_uses_up_no_step`.

### Shuffle modes, and a menu on the Shuffle button, 29 December 2026 (round 168)

- **Shuffle can shuffle three ways.** A new **Shuffle** section in Settings (Listening, between Playback and Queue) chooses **Shuffle order**: **Spotify** (its own shuffle, as before and the default), **Even** (every order of the songs as likely as any other) or **Custom**, with rules: spread out artists, spread out albums, hold back songs played lately, favour rarely played, long ago added or liked songs, keep albums together, and the same order every time with an order number. Code: `src/shuffle.rs` (pure orders, SplitMix64 so a seed repeats), `settings::ShuffleMode`, `settings::ShuffleRules`.
- **Turning shuffle on, off, or to another mode never stops the song.** Even and Custom put their order behind the playing song with a load of that same song at the same place (`LoadSpec::keep_playing`), so the audio carries on, the song is not counted as played again, songs queued by hand stay, and **Now playing from** still names the playlist. Paused, the order goes in at once; playing, it goes in as the next song starts, once that song's own Playing or Paused has said where it is and whether it plays (`LocalState::settled_sequence`), so the song is loaded at its own place, not where the one before it ended. Turning shuffle off, or back to Spotify's, puts the playlist's own order back the same way; a song queued by hand from elsewhere plays out first, since a load of the playlist from a song not in it would start the playlist's first song. Each reorder load puts up to ten songs played here before the playing one ahead of it (or, with none yet, the playlist's rows before it) and starts at the playing song, so Previous steps back as before; a load with nothing ahead of the song would make Previous stop playback. Orders over 500 songs go in 500 at a time; with Repeat on a finished order is shuffled afresh. Until every row of a playlist is read, Spotify's shuffle stands in; an artist, a radio, a search or a plain list always shuffles Spotify's way. An own order is let go when a song from elsewhere starts (another device's load, autoplay), though not for a song queued by hand, even one Next took off the queue before it started, nor for an order's song that Spotify reports under another URI for the same recording, when playback leaves this computer, and at sign-out. Each reorder load keeps the song only for its own play request (`Watch::note_load`, `request_changed`), and a load that has not started within 10 seconds keeps nothing. Known: putting the playlist back loads it from Spotify first, so the song may step back by that fetch's time; with gapless playback off a reorder can cut the sound briefly; and if the engine's own play request for something else (a Next, a song ending) lands between Sirensong noting a reorder load and the load's own request, the keep can pair with the wrong request, a narrow window that is accepted. An odd `shuffle_mode`, `shuffle_menu` or rule in settings.json keeps its default without resetting the other settings. Code: `OwnShuffle`, `set_own_shuffle`, `own_shuffle_next_song`, `Watch::keep_track` in `player.rs`.
- **A menu on the Shuffle button, off by default.** **Menu on the Shuffle button** (Settings, Shuffle) makes a right click, or a long touch on a phone, open the three modes with a tick on the one in use and **Shuffle settings…**; a plain click still turns shuffle on and off. While another device plays, the menu and Settings say Even and Custom work when playing on this computer. Code: `shuffle_menu` in `player_bar.rs`, `Action::SetShuffleMode`, `Action::OpenShuffleSettings`.
- Strings: the Shuffle section's settings, their help, the mode and favour choices, the menu's item and the note on other devices, in all 16 languages.
- Tests: `shuffle_orders_hold_every_song_once_with_the_current_first`, `shuffle_orders_are_the_same_for_the_same_seed`, `shuffle_orders_stop_at_the_load_cap`, `spotify_order_is_the_context_from_the_current_song`, `custom_shuffle_spreads_an_artist_where_it_can`, `custom_shuffle_spreads_an_album_where_it_can`, `custom_shuffle_keeps_albums_together_in_their_order`, `custom_shuffle_holds_back_songs_played_lately`, `custom_shuffle_favours_liked_and_rarely_played_songs`, `shuffle_settings_default_off_and_round_trip`, `shuffle_reorder_load_keeps_the_song_without_a_new_play`, `even_shuffle_while_paused_puts_the_order_behind_the_song_at_once`, `own_shuffle_while_playing_goes_in_behind_the_next_song_and_comes_out_the_same_way`, `own_shuffle_uses_the_engines_shuffle_until_every_row_is_read`, `spotify_shuffle_mode_still_uses_the_engines_shuffle`, `changing_the_shuffle_mode_reorders_behind_the_paused_song`, `a_reorder_at_a_song_change_takes_the_new_songs_place_and_play_state`, `shuffle_off_waits_out_a_song_queued_by_hand`, `an_own_order_is_let_go_when_something_else_plays`, `each_reorder_load_keeps_its_own_play_request`, `a_reorder_load_that_never_started_hides_nothing_later`, `a_song_settles_with_its_playing_or_paused`, `next_onto_a_song_queued_by_hand_keeps_the_own_order`, `previous_in_an_own_order_steps_back_instead_of_stopping`, `a_relinked_song_stays_in_the_own_order`, `odd_shuffle_values_keep_their_defaults_and_the_other_settings`, `the_shuffle_menu_opens_only_when_it_is_on`.

### A folder's whole slice takes a drop, and square nodes, 29 December 2026 (round 167)

- **A playlist dropped anywhere in a folder's slice goes into that folder.** On the map's Tree, only a drop on the folder's own circle (or on something in it) put a playlist in a folder; now a drop anywhere on the folder's coloured slice does, and the slice lights up while a playlist is held over it, so it is clear where it will go. Where slices lie inside each other, the innermost one under the pointer takes it. A node under the pointer still wins over the slice behind it, and a drop on the slice of the folder the playlist is already in changes nothing. With folder colours off there are no slices, and nothing changes. Circles already took a drop anywhere inside a folder's circle. Code: the `dropping` target in `playlist_map` (falls back to `folder_bands`, innermost first).
- **Square nodes.** New setting **Shape on the map** (Settings, Home and map): playlists and folders drawn as circles (the default), squares, or squares with rounded corners. Covers, the colour ring, the playing, pointed-at and found rings, the dragged ghost, and what a pointer is on all follow the shape, and names sit just past a square's side. In the Circles layout a folder that holds the rest stays a circle. Code: `settings::MapNodeShape`, `node_fill`, `node_ring`, `name_place` in `playlist_map`.
- Strings: the new setting, its help and its three choices, in all 16 languages.
- Tests: `a_playlist_dropped_anywhere_in_a_folders_slice_goes_into_it`, `the_maps_nodes_can_be_square`.

### Shift+V steps the visualizer, and a test for a folder's band on a phone, 29 December 2026 (round 166)

- **Shift+V moves the player bar's visualizer to its next kind**: Spectrum, Waveform, Both, and round again. It never hides the visualizer, and a notice names the kind. Until now Shift+V was a temporary key (round 142) that flipped the look beside the waveform seek bar between Fade and "Seek bar moves", and "Seek bar moves" hides the whole visualizer and makes the seek bar move with the sound, so one press seemed to hide the visualizer and set the seek bar dancing. The look is now chosen in Settings only (Look, "Visualizer with the waveform"); Fade stays the default. A click on the bar's empty space still steps through Off as well.
- **When the seek bar moves**: only with the look "Seek bar moves", a visualizer on and a waveform to show, and only while sound plays; paused, its bars settle and it stops. A test checks every combination.
- **A folder's band on a phone**: a new test lays the app out as a phone's panes and holds a finger still on a folder's band. The band's menu opens after half a second and stays once the finger lifts. A folder's menu holds only edits, so it shows only with playback set up here; signed out, a folder has no menu, on its node or its band, on a phone or a computer.

### Long adds in parts, the same song from another playlist, and a half-second press, 29 December 2026 (round 165)

- **Adds and removals in parts of 100.** Spotify takes at most 100 songs in one request ("Too many ids requested"), and an add or removal of more went as one request, so nothing went at all. Now each goes in parts of 100, one after another: an add puts each part after the part before it, and each removal part is based on the list as the part before left it. A part that is refused stops the rest, and the notice says how far it got: "Added 100 of 250 songs to …. The rest didn't go: …". Retry sends only the songs that didn't go, where they belong; once all are in, the notice counts them all. A removal that is refused now offers Retry too, for what is left of it. Dismiss after a partial add reads the playlist again, since part of it is there. Removals of one copy of a song held twice go by position through the playlist service, as before, and are unchanged. Code: `api::client::{PLAYLIST_WRITE_LIMIT, PartedWrite, add_playlist_items_in_parts, remove_playlist_items_in_parts}`, `parted!` and `ApiResponse::PlaylistItemsPartly` in the backend, `App::{add_sent, removal_left}`, `fail_playlist_change`, `retry_playlist_change`, `dismiss_playlist_change`.
- **The playing song in another playlist plays from there.** A row's play control for the song that is playing paused it even in another playlist, though its icon said Play; now only the copy in the list it is playing from pauses, and the same song in another list plays from that list. When it is played from another list on another device, the source the app shows moves with it, and a hand-queued copy of the song stays queued. Code: the row control in `widgets` (`played_copy`), `on_now_playing_changed` (`context_moved`).
- **A long press is half a second on a phone.** egui takes a press held still for 0.8 s as a long press (a menu); on a phone that felt broken next to the phone's own, about half a second, so a phone now takes 0.5 s. Elsewhere 0.8 s stays. Code: `PHONE_LONG_PRESS`, `apply_press_timing`.
- **The Library's search button on a phone.** With Home's map set to keep its own search, the Library hid its search button whenever Home's map was on, even on a phone, where Home's map sits behind the Library tab and can't be seen; now on a phone only a map beside the Library hides it. Code: `sidebar::library_keeps_its_search`.
- Strings: the partial-add notice, and the add, remove and move notices of a refused playlist change (untranslated since they were written), in all 16 languages.
- Tests: `a_long_add_goes_in_parts_of_a_hundred`, `a_refused_part_says_how_far_the_add_got`, `a_long_removal_goes_in_parts_from_each_snapshot` (a stand-in service that refuses more than 100), `a_partly_refused_add_retries_only_the_songs_that_did_not_go`, `a_partly_refused_removal_retries_what_is_left`, `the_playing_song_in_another_playlist_plays_from_there`, `the_same_song_from_another_playlist_moves_the_source_on_another_device`, `a_long_press_opens_a_menu_after_half_a_second_on_a_phone` (egui counts a long press only from touches, and finds what a press lands on from the frame before), `a_phone_keeps_the_library_search_behind_home_s_map`.

### Empty folders, room past a playlist's end, and an Undo after an add, 29 December 2026 (round 164)

- **An empty folder stays.** In the Library with By You on, a folder with no playlists in it was dropped as though it held nothing of By You's; now By You drops only a folder that holds playlists but none of its own, so a folder just made, or emptied, stays where it was, with a count of 0. It can be opened, and an opened empty folder still takes a playlist dropped into it, in the list and in the grid (the grid used to draw nothing and take no drop). On the map an empty folder is drawn as a folder: a circle with room for its name, its own band, and kept on show while it is the open folder under Only. Code: `folder_rows_in` (counts with and without By You), `folders_listed` (a folder with nothing below keeps its own place), `library_grid`, `Node::container` in the map.
- **Create with no name says why.** In New playlist and New folder, Create (or Enter) with the name left empty used to do nothing; now a line in red under the field says "Type a name for the playlist." or "Type a name for the folder.", until a name is typed. Code: `NameMissing`, `name_missing`, `enter_in` in the dialogs.
- **Room past the end of a playlist.** A playlist's page scrolls on half a pane past its last song, so a song dragged to the end has somewhere to land that isn't the last row's edge; a drop there adds at the end. New setting **Room past the end of a playlist** (Settings, Library), on by default. Only playlists, and only when they have songs. Code: `table_contents`'s `end_room`, `settings.playlist_end_room`.
- **"Added" with Undo.** Adding songs that the playlist didn't hold yet (an album dropped on a playlist, for example) ends, once Spotify confirms, in a notice with Undo for 8 s, which takes those songs out again. Adds that went ahead over duplicates, and adds whose duplicate check failed, have no Undo: taking them out would take the copies already there too. Code: `Toast::take_back`, `App::fresh_adds`, `send_playlist_add` (now returns the change's number).
- A phone demo can take its `--demo-show` surfaces from a file `demo-show` beside its settings, since a phone can't be given flags.
- Not yet: a long press on a folder's band on a phone's map opens no menu in one report; egui counts a press as long only after 0.8 s held, and the presses were held 0.65 to 0.9 s, so this is unconfirmed. Also reported, not looked into: in the Library, in Spotify's own order with folders showing, the header's search button is missing.
- Tests: `an_empty_folder_keeps_a_place_of_its_own`, `a_confirmed_add_of_new_songs_offers_undo_that_takes_them_out`; changed: `by_you_keeps_folders_as_they_were_and_drops_those_with_none_of_its_own` (was `..._drops_the_empty_ones`; an empty folder now stays, with and without By You).

### A seek bar with room around it, and boxes behind the controls, 28 December 2026 (round 162)

- **Air above and below the seek bar.** It stands a sixth of the bar's height in from the top and from the bottom (never less than the 12 points it had), so at the usual 112 points it is two thirds of the bar, and a taller bar keeps the air. The times stay centred up and down. Code: `seek_inset`, `BarLayout::progress`.
- **A third of the room across.** The seek bar, as the waveform and as the thin bar before a song is heard, takes a third of the room between the song and the volume, centred where the whole was, but never under 200 points (or the whole, if that is less). The times sit beside it, 8 points off, as before. New setting **Full-width waveform** (Settings, Visualizers, under Waveform seek bar; off by default) gives it all the room again. With the waveform seek bar off, the thin bar keeps all the room. When the song's words go over the seek bar in a narrow window, it keeps all the room too: it is narrow there already. Code: `seek_fit`, `SeekRoom`, `settings.waveform_full_width`.
- **An easy grab.** A press anywhere up and down the seek bar's old room, the bar's height less 12 points above and below, still seeks, and so does one up to 8 points past either end. The screen reader's bounds are that room. Code: `widgets::thin_slider_in` and `wave_slider`'s `hit`, `slider_input`.
- **The time under the pointer.** While the pointer rests over the seek bar without pressing, a small time on a rounded box just over it says where a press there would go, kept inside the bar. Not on a phone. Code: `hover_time`.
- **Boxes behind the controls.** While the visualizer paints behind the bar, the play buttons, the song, the seek bar and its times, and the volume each stand on a soft box of the bar's colour, 85% strong, 10 points past what they draw, with rounded corners and an edge that fades out over 12 points. With the visualizer off or at rest there are none, and the seek bar has none while the Fade veil already covers it. A real blur isn't possible: egui can't read back what it has drawn. New setting **Boxes behind the player bar's controls**, on by default. Code: `soft_box`, `Group`, `painted_boxes`, `settings.player_bar_boxes`; the boxes take a slot over the visualizer, before the veil.
- Tests: `the_seek_bar_keeps_a_sixth_of_the_bar_clear`, `the_seek_bar_takes_a_third_of_its_room`, `a_soft_box_fades_out_past_its_edge`, `a_press_just_off_the_seek_bar_still_seeks`, `hovering_the_seek_bar_shows_the_time_there`, `the_controls_stand_on_boxes_while_the_visualizer_moves`; changed: `the_bar_lays_its_parts_in_order_at_either_end` (the seek bar is two thirds of the bar), `the_waveform_seek_bar_takes_the_thin_bars_place_once_a_song_is_heard` (both take the same room for a press now, so it compares widths), `the_player_bar_defaults_and_round_trips` (the two settings).

### Pane 1's row, and Refresh, 28 December 2026 (round 161)

- **Pane 1 has its row over its page everywhere** (28 December: "Pane 1 has no top bar controls which is a painn"). Before, the row (Library, back, forward, swap) was drawn over pane 1 only while pane 2 held a page too: beside the Library, or with pane 2 hidden, the top bar's Back and Forward and the Library's grip were meant to serve. That was a choice, not a slip, and it is gone. The Library in the middle keeps its own header and no row; a phone, one pane at a time, is unchanged. Pane 1 has no Close (it is the window's own page) and no Move (it has no place among the panes after it; Swap changes it with pane 2).
- **Refresh over every pane** (asked the same evening, after songs added in Spotify's phone app didn't show here): a button in each pane's row after Forward, for the page that pane shows, and **F5** for the page in focus. It is greyed out and reads "Refreshing…" while that page is being read. Pages read from Spotify have it; Search, Settings, the game and local files don't. A playlist with changes still on their way to Spotify waits for them before it is read, so they aren't overwritten (as the menu's Refresh already did).
- **Refresh everything** in the top bar beside Undo and Redo (Ctrl+F5, Cmd+F5 on a Mac): the page in every pane, pane 1's first, then the Library, the queue and the devices. A page already being read isn't asked again, so a second press while one runs changes nothing. In a window too narrow for the arrows it gives way with them; Ctrl+F5 and each pane's own Refresh still work.
- **Of two copies of one song added at the same time, only the one picked dims and goes.** A removal knew its rows only by song and time added, so both copies dimmed, and when Spotify confirmed it the last copy went, which could be the one that was kept; a later read could also take the kept one. Now each removed row knows which copy it was (the nth of how many), only that one dims, and a read drops only as many copies as were removed and still show. Code: `CopyPlace`, `RemovalMark::place`, `App::drop_removed_rows`, `PlaylistChange::marks_row`; test `of_two_copies_added_together_only_the_picked_one_dims_and_goes`. The pane tiles' layout test (rewritten in 160's follow-up) counts Refresh everything among the arrows.
- Not yet: the time a page was last read, a note when Spotify asks us to wait, and checking the open playlist when the window comes back into focus.
- Code: `ui::middle_pane`, `ui::refresh_button_state`, `ui::sidebar::pane_row`, `ui::panes::row`, `App::{page_can_refresh, page_refreshing, pages_on_show, refresh_all}`, `Action::RefreshAll`; `Reload(Page::Library)` rereads the playlists. Tests: `the_two_panes_are_equals` (now beside the Library and with pane 2 hidden too), `refresh_everything_reads_what_is_on_show_once`.

### Undo and redo, and removals that stay gone, 28 December 2026 (round 160)

- **Undo and redo for the Library** (asked 28 December: "Please give undo/redo capability, buttons, and standard hotkeys", after a folder moved by accident). A move, and a folder made, renamed or removed, can be taken back and made again, in Spotify's folders and in Sirensong custom order. Ways in: the notice after the change (Undo, for 8 s), arrows in the top bar beside Back and Forward (greyed out while there is nothing to undo or redo; in a window too narrow for them they give way first, so the bar's narrowest width is unchanged, and the Library's header shows them instead once there is something to undo or redo), and Ctrl+Z, Ctrl+Y and Ctrl+Shift+Z (Cmd+Z and Cmd+Shift+Z on a Mac), left to a text field while one has the keys. The last 50 are kept.
- The way back is planned from the rows before the edit (before the row that followed, after the playlist before, first in its folder, or last; the last row of a folder after another folder goes back in two moves) and is kept only if trying it on a copy brings back exactly those rows. A fuzz test sends every random edit and its undo through the stand-in for Spotify's service: `every_edit_made_can_be_taken_back`. A step the edit itself already made (a row moved to the top of its folder, just before the folder it came after) is left out rather than sent as a move that changes nothing. If the Library has changed since so that a step no longer fits, the kept steps are let go with a note rather than guessed at.
- **Removed songs stay gone** (three songs removed from a playlist kept coming back). Cause: removing a song that came from an add Spotify had confirmed didn't release that add, so the next frame put the song back for up to 10 minutes. Now a removal releases it; a song whose add is still unconfirmed is not removed yet, with a note; a refused add's rows go without anything sent.
- **A new look for changes waiting on Spotify**: no clock icon; a song being added or removed is dimmed until Spotify answers, then a removed one goes (and stays out of a lagging read for 2 minutes). New setting **Show + or − on songs being added or removed**, off by default (on in her copy). A removal Spotify refuses undims and a note says why.
- **Known issue** (to be fixed in round 161): when a playlist holds a song twice with the same time added, removing one copy dims both, and when Spotify confirms, the last copy leaves the screen, even if the first was the one removed. Spotify removes the right one; only the place shown in the list can be off until the next read. Earlier notes said only the picked copy goes; that was wrong for this case.
- Clippy's style warnings from rounds 159 and 160 are fixed, and the pane tiles' layout test now checks what matters (the tiles between the arrows and the version, no two controls overlapping, the field at least 80 pt wide at the window's narrowest) rather than a fixed share of the width.
- Code: `folders::undo_of`, `App::remember_library_step`, `undo_library_step`, `redo_library_step`, `Toast::undo`; `ChangeKind::Remove { rows }`, `RemovalMark`, `App::ready_removal`, `reconcile_removals`, `RowSync::Removing`, `settings.show_change_signs`. Tests: `a_library_move_can_be_undone_and_redone`, `an_undo_that_no_longer_fits_is_let_go`, `the_last_row_after_a_folder_goes_back_in_two_moves`, `a_song_removed_after_its_add_is_not_put_back` and three more on removals.

### An album added to a playlist, 28 December 2026 (round 159)

- **"Add to playlist" on an album's right-click menu** (the list of 28 December), wherever an album shows: cards on Home, in search, on an artist's page and in the Library, and the More menu on the album's page. Every song of the album goes in, through the same duplicate check as any other add; local files are left out. If the album's page has not read all its songs, they are read first.
- A whole playlist could already be added to another from its own right-click menu; that is unchanged.
- Code: `ui::widgets::Adding::Album`, `PickTarget::AddAlbum`, `Action::AddAlbumToPlaylist`, `App::add_album_to_playlist` (reads through `ApiRequest::AlbumQueueTracks`, as Add to queue does); test `an_album_adds_all_its_songs_to_a_playlist`.

### A new playlist from a folder's slice, 28 December 2026 (round 158)

- **Right-click a folder's band on the map** (on a phone, a long press) for the menu its node has, with "New playlist here" (the list of 28 December). A playlist or folder drawn on the band keeps its own menu; the folder stays shut.
- Code: `ui::playlist_map` (`MapState::band_menu`, opening `ui::sidebar::map_menu` on the band); test `a_right_click_on_a_folders_band_offers_a_new_playlist_in_it`.

### Now playing from, and panes that line up, 28 December 2026 (round 157)

- **"Now playing from <name>" on one line** at the top of the Queue (the list of 28 December): "Now playing" and the name in bold, the words between them quiet, the name still a link to where the songs come from. With nothing to name it reads just "Now playing". In a language that puts the name first, a long name is cut short so the words after it still show; on a phone the line keeps to the pane's width.
- **A page in the Library's pane stands level with the other panes**: its row and page started 4 points lower than the middle's, from the margin over the Library's list. That margin now stays out when the pane holds a page, on either side of the window.
- Code: `ui::queue::{now_block, bold_pieces}`; `ui::sidebar` (the Library panel's frame); test `a_page_in_the_library_pane_stands_level_with_the_middle`.

### Word by word at the song's own pace, 28 December 2026 (round 156)

- **Lyrics timed by the line fill word by word at the song's pace** (the wish: "smarter about the word-by-word timing, by adjusting timing from line to line"). A word takes its syllables' share, not its letters'. The pace, in time a syllable, is learned from the 16 lines either side: each line's time to the next over its syllables, near the quickest, since a line that runs into the next is sung up to it and one before a pause is not. A line is sung at that pace, or faster if the next line comes sooner, so a line before a pause ends at the song's pace instead of spreading into the band's part. A syllable lasts 650 ms at most.
- **Measured before it was built**, on 79 songs in four languages with hand-marked word starts (JamendoLyrics), keeping only each line's start: settings chosen on half the songs, reported on the other half. Words within 0.3 s of the truth: 61% before, 70% now; typical error 0.21 s before, 0.14 s now. Lines before a pause gain most (31% to 46% of their later words). The test songs are not in the repo.
- Lyrics with their own word times are unchanged. Syllables are counted by vowel groups. The test songs were all in the Latin script, so a line with any other letters (Greek, Cyrillic, Chinese, Japanese, Korean and the rest) keeps the old spread over its letters, 650 ms a word at most, and isn't used to learn the pace, until songs in those scripts can be measured.
- Code: `lyrics::{Lyrics::pace_near, syllables}`, `PACE_LINES`, `PACE_SHARE`, `SYLLABLE_MOST_MS`, `WORD_MOST_MS`.

### The horizon glow and the idle stage, 27 December 2026 (round 152)

- **The music glows above the player bar** ("Horizon glow", Settings, Visualizers; on by default): a soft skyline rises from the bar's top edge into the page above, up to 40 points, the bass in the middle and the treble out towards the ends, in the cover's colours, and the edge itself brightens on the bass. It lies over the page and under every window and menu, and comes and goes over 0.3 seconds when a song starts or stops.
- **The idle stage** ("Idle stage", same section; off by default, not on a phone): once the pointer has been still for 3 seconds while a song plays, the player bar dims over 0.6 seconds and the music fills it as bars rising from its foot, the bass in the middle. Moving the pointer, a key, a click or the wheel brings the controls straight back; clicks reach them throughout.
- **They cost nothing at rest**: while nothing plays (once settled), while another window is in front, such as a game, and while the window is hidden, neither draws nor asks for a frame. While they draw they ride the visualizers' own frames and rate, so the frame rate is unchanged.
- Code: `ui::player_bar::{glow, horizon_glow, idle_stage, glow_allowed, stage_step, mirrored_level}`; the settings are `horizon_glow` and `idle_stage`; the glow's layer is a sublayer of the background layer.

### Lyrics that fill word by word, 27 December 2026 (round 151)

- **The line being sung fills with the accent word by word, as in karaoke**, in the Lyrics panel and full screen. The line waits in the plain text colour and takes the accent from its start as it is sung, the word being sung filling part way. The lines before and after look as they did.
- **Where the lyrics time their words, the fill follows those times.** Enhanced LRC's word stamps (`[00:12.00] <00:12.00>Hold <00:12.40>me`) are read now, from LRCLIB, a `.lrc` file beside a local song, or its tags, and the stamps no longer show in the words. A transcript timed word by word beside a local song (`song.lyrics.json` for `song.mp3`, as a transcribing tool writes it: `{lines: [{start, end, text, words: [{start, end, text}]}]}`, times in seconds) comes first, before a `.lrc` file; a pause of more than three seconds between its lines shows as the band playing on.
- **Lyrics timed only by the line are spread over the line's words by their length**, each word lasting at most 0.65 seconds, so a line held long before the next fills as it's sung and then waits, rather than crawling until the next line.
- **The setting "Lyrics fill word by word"** (Settings, Appearance), on by default, turns it off: then the whole line lights at once, as before. Words written right to left keep lighting all at once.
- Code: `lyrics::WordAt`, `Line::words`, `Lyrics::sung_chars`, `lyrics::from_word_json`, `ui::lyrics::sung_clips`; the setting is `lyrics_word_fill`.

### The seek bar that moves with the music, smoother, 27 December 2026 (round 150)

- **"Seek bar moves" (Shift+V) now follows the music's spectrum instead of its raw wave**: the bass at the playhead, the treble further out on both sides, within about 100 points of it, fading smoothly into the song's own waveform. The bars rise at once and fall by the clock, so they no longer flicker from frame to frame.
- **A quiet song still moves and a loud one doesn't jump**: the motion is evened out by a gain that follows the song's loudness, quickly when it grows and slowly (over about four seconds) when it falls, so a quiet passage inside a loud song stays quiet. Silence is never lifted into motion.
- **On a pause and between songs the bars settle back into the waveform** instead of snapping, and stop asking for frames once they have.
- **While the pointer is on the seek bar the motion calms to about a third**, so the place a click lands reads steadily; the playhead and the played part stay as they were, and a click still seeks to exactly where it is.
- **While the window is not in front (a game, say), the moving seek bar asks for at most 30 frames a second.**
- Code: `vis::StripGain`, `player_bar::strip_step`, `player_bar::strip_fps`, `widgets::strip_height`.
- **The devices button moved to the left of the top bar**, after listening activity, the queue and lyrics, so every button that opens a pane is together. The account, settings, the mini player, MilkDrop and the version stay on the right.
- **The sleep timer's moon moved from the player bar to the top bar**, after the pane buttons with a wider gap, since it opens a menu, not a pane. A phone, and a window narrower than 600 points, keep it in the player bar. The panels beside the page leave room for it. Code: `topbar::SLEEP_GAP`, `topbar::lead_tiles`, `player_bar::sleep_tile`.

### A click opens in its own pane, Ctrl+click in the other, 27 December 2026 (round 149)

- **A plain click opens a page in the pane it was made in**: the Library's list and its pages, Home's tiles, search, artist and album names, playlists, the map, in pane 1, the Library's pane (pane 2) or any added pane. Until now a click in the Library's list opened in pane 1, and with the Library or Home's map in pane 1 a click there opened in pane 2. That beside-it behaviour stays as a setting, **"Library opens pages beside it"** (Settings, Appearance), off by default. What is asked for outside every pane (the top bar, the play bar, the queue, lyrics, Recents, a shortcut such as Ctrl+L) opens in the pane in use: the one last clicked, with the accent line on top.
- **Ctrl+click opens in another pane.** With two panes, the other one; with one, it opens the Library's pane beside it; with three or more, the pane used before the one clicked in. Holding Ctrl over the window for a moment draws a soft accent outline round the pane a Ctrl+click would land in (the other pane from the one under the pointer). **Ctrl+Shift+click opens a new pane** (with "Allow as many panes as can fit"; without it, as Ctrl+click). The pane clicked in keeps the keys.
- **The keyboard does the same**: Enter on a focused item opens it here, Ctrl+Enter in the other pane, Ctrl+Shift+Enter in a new one. A Ctrl shortcut with no click or Enter (Ctrl+H, Ctrl+L, Ctrl+,) opens where it always did, in the pane in use.
- **The menus offer "Open here", "Open in pane N"** for every other pane shown (and pane 2 while it is hidden, which then shows), **and "Open in a new pane"**. A phone keeps its one-pane menus.
- **Unchanged on purpose:** Ctrl+click on a song row's body still adds the row to the selection; Ctrl+click on an artist or album name inside the row opens it in the other pane, and does not select. Middle click keeps scrolling the page (its setting), so it does not open anything.
- Code: `Pane`, `Action::OpenFrom`, `Action::OpenInPane`, `App::open_from`, `other_pane`, `pane_trail`, `outline_where_ctrl_opens`; the setting is `library_opens_beside`.

### A sleep timer, and a visualizer at the screen's rate is paced by the screen, 27 December 2026 (round 148)

- **A visualizer asking for the screen's own rate** (60 frames a second on a 59 or 60 Hz screen, or more than the screen shows) is now paced by the display, as Uncapped is, instead of a timer. The timer's deadline now and then fell just after the screen had composed a frame, so that frame waited for the next one and the rate dropped. Slower rates keep their timer. Code: `theme::display_paces`, `theme::note_screen_hz`.
- **A sleep timer**: a moon beside the volume stops the music after 15, 30, 45 or 60 minutes, or at the end of the song playing; the same menu turns it off. On a phone it is among the player's extras. Code: `sleep.rs`.
- **`sirensong frame-rate`** also says what a moving visualizer asks for: a rate, the screen's own, or none. A low reading while the app asks for the screen's own rate means frames are lost below the app: for instance, a graphics driver's limit on windows in the background (NVIDIA's "Background Application Max Frame Rate").

### Every pane's dots move it, Home's tiles keep whole names, 27 December 2026 (round 147)

- **Each pane added with Open in a new pane has the six dots** at its top centre, like the Library and pane 1. Dragging them moves the pane among the others; a line shows where it lands. The arrows in its row still move it one place. The keys stay with the pane they were for when another moves past it.
- **Home's shortcut tiles cut a long name with an ellipsis**, on two lines at most, never in the middle of a letter, and show one column once two would be under 200 points each.
- **A spinner or a fading notice asks for about 30 frames a second**, not the display's rate, so a spinner left up by a slow request costs less while nothing else moves.

### More panes, repeats in Recents, a rewind is the same play, 27 December 2026 (round 146)

- **More panes** (Settings, Appearance): "Allow as many panes as can fit" (off by default) adds **Open in a new pane** to the menus of playlists, albums, artists and shows. Each new pane stands after pane 1 in the middle with its own back, forward, move left, move right and close buttons, its own history and its own width (drag the line on its left). As many fit as the window holds at their narrowest (360 points a page, 300 for the Library's pane) with the Library open; the Queue, Lyrics and Listening activity are left out of that count. When there is no room, a notice says how many fit and what to do. The sub-setting **"Allow any number of panes"** lifts the limit: panes narrow alike down to their least, then scroll sideways (Shift+wheel, or the scroll bar). Turning either off closes nothing. The panes, their order and widths are kept in the session and come back after a restart. The pane last clicked has a thin accent line on top and takes the list keys. A phone hides both settings and the menu item: it shows one pane at a time. Code: `App::extra_panes`, `in_extra_pane`, `with_extra_page`, `Action::InPane`, `ui::panes`.
- **Repeats in Recents**: plays of the same song in a row (by recording) show as one row with ×N before the title, the newest time on the row and the others on hover. View only: the history keeps every play. Settings, History: "Count repeats in Recents", on by default.
- **A rewind is the same play.** A song played again counts as a new play only once the last play reached its last fifth (80%), as on repeat or after it ended. A rewind, a pause or a restart of the app before that carries on the same play: the furthest point reached is kept with the play (`furthest_ms` in history.json), so this holds across a restart. Plays already in history.json that one would now count as one (such as a double from a restart) are shown as one row; none is deleted.
- **"Play on this phone?"** is now in every translation.

### Recents, the playing song everywhere, playlists in folders, 26 December 2026 (round 144)

- **Recents start with the song before the one playing.** The song playing now is in the player bar, not in Recents: it joins them when it ends, whether it was paused on the way or not. A song played twice, chosen again or on repeat, is two rows once both plays end; repeat one on another device counts a new play when the song starts over after more than half of it.
- **The playing song is lit wherever it is listed**: playlists, albums, search, the queue, Recents, the Library and artist pages, in both panes, each copy in a list that holds it twice. It is known by its track, and by the other ids Spotify keeps for the same recording (a track relinked for the market, the same ISRC on a single and an album), never by its title, so a live version or a cover stays unlit. The moving bars stay only on the row it plays from; elsewhere it takes the colour. The shared check is `App::is_current_recording`.
- **"New playlist here" on a folder's menu**, and on the menu of a playlist inside a folder, in the sidebar and the Library, in both panes. The name is asked for at once; the playlist goes into that folder, which opens to show it, and the page shown stays. Spotify makes a new playlist first in the library, so it is moved into the folder as Move to folder does, and a move Spotify refuses takes the playlist away again rather than leave it outside. A playlist inside a folder also offers **New folder here**; a folder already offers New folder inside, and the empty part of the sidebar still makes one at the top.
- **The top bar keeps only the pane tiles beside the search field** (lyrics, queue, listening activity). Everything else is back on the right as before round 131, the devices tile with the other buttons, still in the top bar.
- **The player bar's visualizer keeps to a box**: two thirds of the bar's height, centred, with a sixth clear above and below. No bar, peak or glow leaves it at any height or scale.
- **The player bar's grab lines are gone.** It still resizes from its top edge; the cursor shows where.
- **The panes' six dots sit at the top centre** of each pane, evenly spaced on whole pixels. Dragging works as before.

### A key for the visualizer's look, 26 December 2026 (round 142)

- **The Top edge look is gone, and Fade is the default.** Squeezed into a thin band the visualizer lost its shape. Settings saved with Top edge now show Fade; Seek bar moves stays as chosen.
- **Shift+V flips the player bar's visualizer between its two looks** beside the waveform seek bar: Fade and Seek bar moves. A notice names the look it is on. It works anywhere in Sirensong except while typing in a text box. It was temporary; round 166 gave Shift+V to the next visualizer instead.

### One map at a time, across both panes, 26 December 2026 (round 141)

- **"One map at a time" now covers the Library in both panes.** While pane 1's Library shows a map, pane 2's Library shows its list or grid, as it does while Home shows the map; its map views say "Pane 1 shows the map now". Turning the setting off lets both maps show.

### The crash notice on the desktop, 26 December 2026 (round 140)

- **After a crash, the next start says so**, as the phone does: "Sirensong stopped last time", with what the panic log recorded and a **Copy report** button. Links, addresses, Spotify URIs and token-shaped words are hidden first. Each crash is shown once; the panic log itself stays as it was, for bug reports. Crashes from before this version are not shown.
- The crash dialog's words are now in every translation.

### The visualizer and the waveform seek bar, 26 December 2026 (round 139)

- **A choice for how the player bar's visualizer and the waveform seek bar share the bar**, in Settings > Visualizers, beside the waveform's rainbow switch: **Fade** (the visualizer fades out around the seek bar), **Seek bar moves** (no visualizer behind it; its bars near the playhead move with the sound) or **Top edge** (the visualizer keeps to a thin band along the bar's top). Top edge is the default for now. It changes at once, while music plays. With only one of the two shown, nothing changes.

### The Library in both panes, 26 December 2026 (round 138)

- **Both panes can show the Library at once.** With the Library in pane 1, pane 2 no longer hides: it shows its own Library until it holds a page. A playlist opened from either still opens in pane 2.
- **Each pane has its own "Show as".** Pane 1 starts as pane 2 looks; a view chosen in pane 1 (list, grid, circles, tree or relations) stays pane 1's, and pane 2's stays pane 2's. Each map keeps its own place and zoom, and each Library its own search line. On a phone the menus still show the Library in one place at a time.

### Full speed out of focus on Windows, 26 December 2026 (round 137)

- **Windows no longer slows a moving visualizer when another window has focus.** With "Full rate when not focused" on, while the window is shown and a visualizer is moving, Sirensong asks Windows not to throttle it (no EcoQoS, no coarser timers). Once nothing moves, the window is hidden or energy saver is on, Windows' own choices stand again. The hidden-window saving is unchanged: the opt-out steps aside whenever it is written.
- **`sirensong frame-rate` prints the window's frame rate** over the last three seconds, and whether it is in focus, shown and held at full speed (`--raw` for tab-separated fields), like `now-playing`, over the same local channel.
- **"In no folder" is now "Uncategorized"**, on the map's box and in the map settings, with each translation's own word.

### The seek bar's colours, 26 December 2026 (round 136)

- **The waveform's colour tells bass from treble on one scale for every song.** Where a moment's sound centres across the low, middle and high bands, evened against pink noise, sets its colour: a bass-heavy song is warm and a bright one cool, the same in every song. A song whose sound hardly changes is spread about its place on the scale, up to four times, so its verse and chorus still differ.
- **Colours turn in hue, not only in brightness.** In the theme's colours the waveform turns up to 60 degrees either way about the accent, the accent itself in the middle; in rainbow colours it runs from red to blue. Lightness rises in even steps from bass to treble (in OKLab), so no colour reads as louder than another, and bass is no longer dimmed towards the bar.
- **Heights leave room at the top.** They run in decibels from the song's quiet parts to a little above its loudest, so loud sections keep their shape instead of standing as flat blocks. Measured on three test songs and on the waveforms kept on this computer: bars at full height went from 22% to none on a test pop song and from 5% to under 1% on kept songs, while the heights vary as much as before (their spread 0.230 against 0.236); the hues used went from about 9 degrees to about 63 on kept songs.
- Kept waveforms are read as before; nothing needs hearing again.

### Kept playlists fill while open far down, 26 December 2026 (round 135)

- **A playlist kept whole is read to its end even while it is open far down its list**, as after scrolling a long one or playing from deep in it. Before, reading it whole waited for the list to be closed, so one in use stayed part read. Now the missing rows are read one page at a time into the background, around the rows shown, and saved whole once every row is held. Nothing shown moves, nothing plays differently, and the reads still wait while Spotify holds requests back.
- **A wait that lasts is named in the log**: when reading a kept playlist whole has waited two minutes for one reason (not connected, offline, Spotify holding requests back, a save still out and so on), the log says which, without naming the playlist.

### A steadier spectrum, 26 December 2026 (round 134)

- **The player bar's spectrum no longer brightens and dims as a whole.** The flash of light along the foot of the bar with each bass beat is gone; it was what made the whole bar pulse. Each bar is as bright as it is tall, and no brighter.
- **The bars read the sound on a fixed scale**, as most analysers do: a longer window (2048 samples), bands spaced evenly in pitch from 40 Hz to 16 kHz, levels in decibels from -60 to -12 dB of full scale, and the treble lifted 3 dB an octave so the right of the bar isn't dark. Quiet passages stay low, loud ones high, and the bars still rise at once and fall by the clock. Measured on three test clips: on a dense one the whole bar's frame-to-frame jump in brightness is six times smaller, on one with a wide range three times smaller, and a quiet one, nearly black before, now uses a quarter of the height instead of 3%. The mini player's Winamp analyser is unchanged.

### Two equal panes, 26 December 2026 (round 132)

- **The middle page and the Library's pane are pane 1 and pane 2**, with the same powers. Either holds any page but the Library, Home, Search, Settings, the Queue and the game included; pane 2 starts at the Library as before. Both have the same row over their page: the Library, back, forward and "Swap the panes"; pane 2's also hides it. Whichever pane shows the Library has its "Show as" buttons.
- **Names follow**: "Open in pane 2", "Show pane 2" and "Hide pane 2" (Ctrl+B), "Show or hide pane 2" among the shortcuts, "Compact library list" in Settings, in every language. Settings keep their keys, so nothing she set changes.

### Full copies on the phone, 27 December 2026 (phone, on round 151)

- **The phone asks Android whether it is on Wi-Fi** (the network-state permission, which needs no prompt). That is all it lets the app see, and full copies need it so they never use mobile data. With it, a playlist's menu offers Keep a full copy on the phone too, and its songs are read only on Wi-Fi. Settings, under Storage, says so in one line: Full copies on Wi-Fi only.

### Paint mode's bar on a row of its own, 29 December 2026 (round 174)

- **Painting no longer covers the Library's own buttons, and its bar no longer runs into the rows or the map.** The bar used to shorten the pane in a way that also sent the rows and the map back to the pane's top, over its header, and down into the bar. Now the header and its buttons keep their places, the bar takes a row of its own along the foot, and only the rows or the map above it get shorter; with paint off, everything is where it was. Code: `ui::item_colour::paint_bar` gives back the room above it; `ui::sidebar` draws the body there.
- **The bar is as tall as its colors need, while 96 points stay for the rows** (and at least half the pane is its to take); in a very small pane what doesn't fit scrolls, and the brush above still turns painting off.
- **While a pane paints, the map in it may shrink below its usual smallest (to 48 points)** so it gives way to the bar rather than run under it, with its choices still under it.
- A test paints in both panes, in list, grid, Tree and Circles, 230 and 380 wide, at three window sizes, and checks the header's buttons stay put, the rows and the map stay above the bar, and paint off puts everything back: `paint_bar_takes_a_row_of_its_own_and_hides_nothing`.

### About is Sirensong's own, 29 December 2026 (round 175)

- **Settings > System > About now leads with Sirensong:** its icon, "Sirensong v175", and a line on what it is. Spotifast's version is no longer in the headline, and the heart line about the original author is gone from the top.
- **The original's credit and license stay readable, smaller, at the end:** "Based on Spotifast 0.17.3 by Carmine Paolino, under the MIT License.", the name linking to the author's website as before, and "Read the license" opening the license in Sirensong's repository; then "Built with Rust, egui, and librespot. Not affiliated with Spotify." Nothing personal is on the card. Code: `ui::widgets::credit`, `credit_sentence`, `license_url`.
- **The built-in skin's card in Appearance says Sirensong** instead of Spotifast (only its label; the skin is the same).
- Test: `the_about_card_credits_the_author` checks the headline, that "Spotifast" appears only in the credit, and that both links open the right pages.

### Recycling bin, 29 December 2026 (round 176)

- **Deleting a playlist, or taking one someone else made out of the Library, now puts it in Sirensong's recycling bin first.** A copy is kept on this computer: its name, description, songs in order with their added dates, cover, color, and where it sat (its folder and the playlist above it). Only once the copy is written does the playlist go; if it can't be written, or Spotify gave fewer songs than the playlist holds, nothing is taken out and a notice says why. A playlist listed nowhere in Sirensong gets its name and cover from Spotify first; if Spotify can't give them, no copy is kept and the playlist isn't taken out. The delete question for your own playlists now says it goes to the recycling bin. Code: `recycle_bin`, `ApiRequest::RecyclePlaylist`.
- **Each account has its own recycling bin** (a folder an account under the state folder's `recycle-bin`, and each copy names its account). The page lists only the signed-in account's playlists, and Restore, Restore as new and Delete from bin refuse another account's copy. Signing out empties the page and takes Undo off its notices; a restore still on its way is dropped. Until Spotify says who is signed in (as with no network), the page shows the account signed in last; restoring still needs Spotify, and Restore then says "You're offline". Restore for a copy that has left the bin meanwhile says "That playlist is no longer in the recycling bin."
- **A playlist deleted twice keeps both copies**: no copy is ever written over. If Spotify refuses to take the playlist out, only the copy just made leaves the bin; if the answer is lost (a network or server error), the copy stays, since the playlist may be gone.
- **Songs come from a page file on disk only if it is of the version Spotify told this session**; otherwise they are read from Spotify.
- **The notice "Moved to the recycling bin" has Undo**, which restores it at once.
- **Settings has a new Recycling bin page, last in the list:** each deleted playlist with its cover, name, song count, date deleted and folder, newest first, with Restore and Delete from bin; Empty recycling bin; and a switch, Keep deleted playlists forever, on by default. Turned off, copies older than 90 days are deleted (when Spotify says who is signed in, and when the page opens), but never one being restored, one already part made again as a new playlist, or one Restore as a new playlist is being asked about. Turning it off counts the copies that old in every account's folder on this computer and, if there are any, first asks ("N playlists deleted more than 90 days ago will be removed from the recycling bin"); Cancel keeps it on, and OK deletes them from every account's folder. Delete from bin and Empty ask first; Empty deletes the copies listed when it asked, never one being restored. The page is searchable by playlist name. Files in the bin that can't be read are never shown and go once a day old.
- **Restore follows the playlist again**, lists it at once with its color, and puts it back after the playlist it followed or into its folder; if the folder is gone it stays at the top and the notice says so. If Spotify no longer has it, Sirensong asks whether to restore it as a new playlist (new link, followers lost, added dates become today, local files can't go in); yes makes it again with its name, description, songs in order and cover. Only "no such playlist" from Spotify (404 or 410) offers that; a refusal (400 or 403) is a plain failure and the copy stays. The new playlist is noted in the copy as soon as it is made (if that can't be written, nothing more is done), and its songs go in parts of 100, each noted once Spotify has it: if only some songs go in, or its cover doesn't, the notice says so and the copy stays in the bin, and Restore goes on with that same playlist (adding only the missing songs, or only the cover) instead of making another, following it again first in case it was taken out elsewhere. If Spotify no longer has that new playlist (when following it, or when an add is refused as not found and reading it says so too), the copy forgets it and Sirensong asks again whether to restore as a new playlist. A collaborative playlist comes back as an ordinary one (Spotify can't make a new playlist collaborative this way).
- Not done (left for 176b): a Recycling bin entry in the Library.
- Untested live: restoring a really deleted playlist on Spotify (following it again, and the restore-as-new path against Spotify). Tests cover these with recorded answers only: in `recycle_bin`, `the_copy_is_kept_before_the_playlist_is_taken_out`, `a_short_read_keeps_no_copy_and_takes_nothing_out`, `no_copy_no_removal_and_only_a_refused_removal_drops_the_copy`, `a_whole_page_file_of_the_version_told_gives_the_songs`, `a_playlist_listed_nowhere_is_read_for_its_name_and_cover`, `restoring_follows_again_and_empties_the_entry`, `recreating_goes_on_with_the_same_new_playlist`, `a_failed_add_after_making_it_goes_on_with_the_same_playlist`, `a_cover_that_failed_is_tried_again_alone`, `songs_are_added_and_noted_a_part_at_a_time`, `a_remade_playlist_gone_since_is_forgotten`, `an_unreadable_unlisted_playlist_is_not_taken_out`, `a_prune_spares_remakes_and_restores_and_reaches_every_account`, `an_account_sees_only_its_own_copies`, `a_copy_is_never_overwritten`, `broken_files_go_once_a_day_old_and_a_missing_time_is_the_files`; in `app`, `a_deleted_playlist_goes_to_the_bin_and_undo_restores_it`, `a_version_told_this_session_goes_with_the_copy`, `a_gone_playlist_offers_a_new_one_and_a_refusal_does_not`, `a_partly_remade_playlist_keeps_its_copy`, `the_bin_prunes_only_when_not_kept_forever`, `emptying_the_bin_deletes_what_it_asked_about`, `the_bin_belongs_to_the_account_signed_in`, `the_bin_shows_the_last_account_until_spotify_says`, `a_copy_asked_about_stays_and_a_missing_one_says_so`; and `the_recycling_bin_page_lists_kept_playlists_and_asks_before_deleting`.

### Top bar, panes and player bar, 29 December 2026 (round 177)

- **The top bar reads back, refresh, forward**, then undo and redo. Where a narrow window (or a phone) drops the undo arrows, refresh goes with them, as before, so the narrowest bar keeps its room. Code: `topbar::nav_order`. Test: `refresh_stands_between_back_and_forward`, and `the_top_bar_spans_the_window_with_back_in_its_corner` checks the order on screen.
- **Back and forward are always there in every pane**: over a page, over the Library in the middle, and in the extra panes, greyed where there is nowhere to go (not over the Library at the side, which is no page of a history and has no room for them at its narrowest), with "Nothing to go back to" or "Nothing to go forward to" under the pointer; the top bar's greyed ones say so too. A phone keeps its own Back. To keep the Library's heading room, its header now spaces its buttons tightly, and a long heading may go down to 12 points. Code: `sidebar::history_buttons`, used by `pane_row`, the Library header and `panes::row`. Test: `back_and_forward_stand_over_pane_pages_not_the_side_library`.
- **The arrow over the player bar's cover toggles in place**: up docks the cover large under the Library, as before; once docked, the same spot shows a down arrow that puts it back. Both have names under the pointer ("Expand the cover", "Collapse the cover"). Code: `player_bar::cover_toggle`, one small function, so the look can change later. Tests: `the_cover_arrow_toggles_in_place`, `the_bar_reads_loop_heart_add_cover_and_the_cover_arrow_toggles`.
- **The player bar's cover is larger**: the room above and below it is half what it was, at any bar height (84 points at the usual 112); the bar keeps its height. A narrow window's bar, whose words go over the seek bar, and the stacked bar (a phone's, or a narrower window's) keep the 56-point cover, so the seek bar keeps its room. Code: `player_bar::bar_cover_side`. Test: `the_song_reads_heart_add_cover_words_with_half_the_gaps`.
- **Past the loop button the bar reads heart, add, cover, words.** The heart is larger (22 points) and stands before the cover; the new add button (a plus in a circle, "Add this song to a playlist") opens the same checklist of Liked Songs and playlists as a liked song's heart, for any song, liked or not. A podcast's episode has neither. The song's room grows by what they take, so the words keep theirs. The stacked bar keeps its cover, words and heart. Prepared for round 178's movable bar: the song's parts are a list (`SongPiece`, `BAR_SONG`, `SongLook`) laid out by one function (`song_slots`), so their order can come from a setting. Code: `player_bar::add_button`, `playlist_checklist`.
- **New setting, Small waveform's place** (Settings, Visualizers, under Full-width waveform, while the waveform seek bar is on and not full width; computers only): Left, Center or Right, Center by default as before. The times stay beside the seek bar. Code: `WaveformPlace`, `seek_fit`. Tests: `the_small_waveform_stands_where_chosen`, `the_player_bar_defaults_and_round_trips`.
- **The mute tile moved right of the volume triangle** (computers): the same speaker tile as before, always there, now between the triangle and the percent box, and it keeps its room when the triangle gives way in a narrow window. A phone's bar keeps its mute tile where it was. (A "Mute button" setting tried in this round is gone again; a settings file that still holds it loads as before.) Code: `player_bar::mute_tile`, `MUTE_ROOM`. Tests: `the_mute_tile_stands_right_of_the_triangle`, `the_mute_tile_keeps_its_room_beside_the_percent_box`.
- Review fixes: Done in the add or heart checklist changes Liked Songs only if its check was changed since the checklist opened, so a like that comes in meanwhile is never undone (`PlaylistChecks::saved_change`, test `done_leaves_a_like_that_changed_while_the_checklist_was_open`); the add button shows only for a Spotify song, not a local file or an empty uri (`player_bar::addable`); an unknown Small waveform's place or Play buttons side in the settings file falls back to its default alone; German names the previous-song button "Vorheriger Titel", apart from Back.
- Tests that dragged the song from a fixed point on the old cover now use `NOW_PLAYING_COVER_X`; the translated player bar test accepts any of the same-named buttons.
- Not done here (round 178): moving the player bar's parts around.

### Recycling bin and phone fixes, 29 December 2026 (round 178)

Fixes from the phone pictures of rounds 174 and 176.

- **A bin row's buttons go under its words when narrow**: where the cover, the name and its details, and Restore and Delete from bin don't fit in one row (as on a phone), the buttons take a row of their own under the words, lined up with them; wide, they stay at the row's right edge, as before. Code: `settings::bin_entry`, `BIN_WORDS_MIN`. Test: `the_recycling_bin_rows_put_their_buttons_under_the_words_when_narrow`.
- **Empty recycling bin counts only what goes**: a copy being restored stays, so the question counts the others and adds "Any playlist being restored stays in the recycling bin."; with every copy being restored it says "Nothing to empty yet", with an OK, instead of offering to delete 0 playlists. Code: `Dialog::ConfirmEmptyBin { keys, restoring }`. Test: `emptying_the_bin_counts_only_the_copies_that_go`.
- **A bin request with no answer comes back with an error**: after 90 seconds (`BIN_ANSWER_WAIT`) a playlist on its way into the bin is listed in the Library again, with "No answer about moving “…” to the recycling bin, so it stays in the Library. Try again later.", and a copy being restored says "No answer yet about restoring “…”. Restore can be tried again once one comes." and keeps waiting. An answer that comes later still counts: the playlist goes after all, or the copy is put back. Code: `App::expire_bin_waits`, `BinWait`, `Restoring`. Test: `a_bin_request_with_no_answer_comes_back_with_an_error`.
- **The demo answers the recycling bin itself**: while offline, the demo's bin requests are answered on this computer (`Backend::answer_bin_locally`, `Command::DemoBin`, `DemoBinRoute`). Copies are kept, read and taken out of the demo account's folder as for real; following, reading back, making and adding to a playlist all succeed without asking Spotify, and no cover is fetched. So a demo copy keeps no songs, and a playlist put back from it has no cover picture. The rest of the app stays offline as before. Test: `the_demo_answers_the_recycling_bin_itself`.
- **On a phone the Colors page has no list of its own**: its rows are the page's, so a drag that starts on them scrolls the page; only the rows in view are drawn. A computer keeps the scrolling list. Code: `colours::items`. Test: `the_colors_page_has_no_list_of_its_own_to_scroll_on_a_phone`.
- **The equalizer fits a phone**: its eleven sliders keep their size where there's room, go narrower side by side where there isn't, and take two rows where even that won't fit; each label is centered under its slider. Code: `settings::eq_fit`, `eq_slider`. Tests: `the_equalizer_sliders_fit_the_width`, `the_equalizer_fits_a_phone`.
- **Device name says phone on a phone**: "How this phone appears in Spotify Connect." Test: `the_device_name_row_says_phone_on_a_phone`.
- Not changed: the Recycling bin's description still says copies are "kept on this computer" on a phone too.

Fixes from the review of round 178:

- **One bin request per copy at a time**: a copy whose put back had no answer in time stays in `App::restoring`, marked `late`; its row still says Restoring…, Restore and Restore as a new playlist send nothing, Delete from bin and Empty recycling bin leave it, until its answer comes. A playlist whose way in is late is not sent again either, from Delete or the heart: "Still waiting for an answer about moving “…” to the recycling bin." Test: `a_late_restore_is_not_asked_again_and_settles_only_itself`, `a_late_recycle_is_not_sent_again_and_settles_only_itself`, `emptying_the_bin_counts_only_the_copies_that_go`.
- **The backend refuses a second one too**: while a bin request for a copy (or a playlist going in) runs, another for it is answered at once with `ApiError::Busy`, nothing asked of Spotify. Code: `BinBusy`, `BinClaim`, `bin_refusal`. Test: `a_second_bin_request_for_one_copy_is_refused_while_the_first_goes_on`.
- **An answer settles only its own request**: bin requests are numbered (`request` in `RecyclePlaylist`, `RestoreFromBin`, `RecreateFromBin`), answered as `ApiResponse::BinAnswer`, and waits are kept by number, so a late answer can't take a second try's timer or row. A heart's own `PlaylistFollowChanged` no longer ends a bin wait. Code: `App::answered_bin`, `follow_changed`.
- **Equalizer sliders in a row share a top**: a row is `horizontal_top`; centered, each slider stood a little lower than the one before. Test: `the_equalizer_fits_a_phone` checks every label's top in a row, on a computer and on a phone.
- **A swipe between the equalizer sliders scrolls on a phone**: there a slider takes a drag only on an 18-point strip around its track (`EQ_PHONE_GRAB`, less egui's own reach); a computer's sliders take it across their width, as before. Test: `a_swipe_between_the_equalizer_sliders_on_a_phone_moves_neither`.
- **Equalizer rows never run past the edge**: where even two rows don't fit, `eq_fit` takes more. Test: `the_equalizer_sliders_fit_the_width` tries every width from 10 to 1400 points.
- **The Colors test scrolls**: in a page shorter than its rows, only the rows in view are drawn and the page is as tall as with all of them. Test: `the_colors_page_has_no_list_of_its_own_to_scroll_on_a_phone`.

Fixes from the second review of round 178:

- **A bin request is never waited on for ever**: a bin answer goes to the app even when a grant it ran under was renewed meanwhile; before, the backend dropped it, and the row said Restoring… (or the playlist refused Delete) until sign-out. A request whose task stops before its answer (cancelled, or a panic in a debug build; a release build stops on a panic) says so as its `BinClaim` is let go: `ApiResponse::BinUnanswered` under its number, sent after the claim holds nothing, so a new request for it is not refused. Only that request's wait ends: a playlist going in is listed again and can be deleted again, "Moving “…” to the recycling bin stopped without an answer. It can be tried again."; a copy offers Restore again, "Restoring “…” stopped without an answer. Restore can be tried again." The claim stays the last guard, so two requests for one copy or one playlist still never run at once. Code: `BinClaim::until_answered`, `BinClaim::answered`, `App::unanswered_bin`. Tests: `a_bin_answer_goes_out_after_its_grant_was_renewed`, `a_bin_request_stopped_before_its_answer_says_it_ended`, `a_bin_request_that_ends_without_an_answer_is_not_waited_on`.
- **A Delete refused as busy doesn't say the playlist stayed**: after a reconnect the first request may still be going and may still take it out, so it says "An earlier request to move “…” to the recycling bin may still be going, so this one wasn't sent. Try again in a while." Test: `a_second_recycle_refused_as_busy_says_the_first_may_still_go`.
- **Delete from bin is greyed out while a copy is being restored**, also when its answer is late, with "Any playlist being restored stays in the recycling bin." on hover; confirmed from a question asked before, it says the same instead of nothing. Tests: `the_recycling_bin_page_lists_kept_playlists_and_asks_before_deleting`, `a_bin_request_that_ends_without_an_answer_is_not_waited_on`.
- **The recycle timeout says what happens**: "No answer yet about moving “…” to the recycling bin, so it's back in the Library for now. It can be tried again once an answer comes." instead of "Try again later", which was refused until the answer. Test: `a_bin_request_with_no_answer_comes_back_with_an_error`.

### Arrangeable player bar, 29 December 2026 (round 179)

- **Each part of a computer's player bar can be hidden and moved**: Play buttons (the five as one block), Heart, Add button, Cover, Title and artists, Seek bar, Volume triangle, Mute button and Percent box. Settings, Look, Play bar (after Appearance; computers only) has a checklist of them (all ticked by default; Percent box is the same switch as Volume percent box), Snap to places (on by default), Arrange in the bar (an Arrange button) and Reset play bar. A hidden part takes no room: the others close up and the seek bar takes what is left. Code: `settings::BarItem`, `BarSlot`, `player_bar_layout`, `player_bar_snap`; `player_bar::arrange`.
- **Arrange mode**: each part gets an outline and is dragged along the bar; a small panel over the bar holds the hint, the same checklist, Snap to places, Reset play bar and Done; Esc also ends it. Meanwhile the bar's own controls are drawn greyed and do nothing: any action they push is dropped and the seek and volume previews are put back, so a drag never plays, seeks, sets the volume or writes to Spotify. The visualizer click and the bar's height grip rest too. A phone's stacked bar, or a window narrow enough for it, ends arrange mode. Code: `player_bar::show_bar`, `draw_parts`, `arrange::overlay`, `arrange::panel`.
- **Snap to places on**: a drop lands in the nearest gap of the row (an accent line shows where), changing the order; parts before the seek bar's place line up from the left end, those after it from the right. **Off**: the part stays where it was dropped, its middle saved as a share of the bar's width and kept wholly inside the bar, lifted out of the row while the rest close up. A free seek bar is 320 points wide (or the bar, if narrower). Snapping a free part puts it back in the row. Code: `arrange::snap_place`, `moved`, `freed`, `free_share`.
- **Left as it came, the bar lays out exactly as in round 178**, giving way the same in a narrow window (volume triangle first, then the words over the seek bar; the words go over it only while both show in the row). The arrangement is stored only once it differs from the default; choosing the Play buttons Left or Right puts it back to that side's default, and Reset play bar puts back the default and turns the percent box on. A settings file's arrangement is made whole: a part named twice keeps its first place, a part this version doesn't know is skipped (the rest kept), anything but a list is the default, and a missing part comes in at its default place. Code: `settings::bar_normalized`, `lenient_bar_layout`. Tests: `the_arranged_bar_lays_out_as_before_by_default` (keeps round 178's `BarLayout` as the reference: both sides, with and without the percent box, seven widths, three heights, every part and song piece), `the_arranged_player_bar_round_trips_and_forgives`, `an_arrangement_is_made_whole`, `a_dropped_part_snaps_to_the_nearest_gap`, `a_free_part_stays_inside_the_bar`, `a_hidden_part_takes_no_room`, `hiding_and_resetting_keep_the_settings_tidy`.
- **No Check for updates on a phone**: an Android build shows neither the About button (nor an Update to button) nor the update rows, and a search for "Check for updates" no longer finds About there. Computers unchanged.
- Not done: the phone's stacked bar keeps its own fixed parts; no keyboard way to move a part.

### Play bar on one scale, arrows in every pane, 30 December 2026 (round 181)

- **Back, Refresh and Forward over every pane**, at the same spots whether the pane shows a page or the Library, greyed when there is nothing to do ("Nothing to refresh here" under the pointer on a greyed Refresh). The Library's own buttons (show the Library here, swap the panes, put the Library back at the side, hide pane 2) stand at the row's right end, so they never push or replace the arrows. A phone keeps its own header. Code: `sidebar::nav_buttons`, `sidebar::pane_row`, `panes::row`, `ui::middle_pane`. Test: `back_refresh_and_forward_stand_in_place_over_every_pane`.
- **The computer's bar on one gap scale**: what each part draws (an icon's ink, a tile's edge, the words) stands g = 8 points from the next inside a group and G = 16 between groups: the play tiles g apart (laid on whole pixels, so they read alike at any zoom), the loop tile G from the heart, heart g add, add G cover, cover g words, the times g from the seek bar, the volume triangle g mute g number. The volume number now starts from the box's left, a gap from the mute tile, whatever its digits. Arranged bars keep the scale (a run's parts g apart, G between runs). Measured before and after in her bar's pictures: repeat to heart 28 px became 12, heart to add 12 became 6, mute to number 14 became 6 (at 0.8 px a point). Code: `player_bar::GAP`, `GROUP_GAP`, `SongLook::inset`, `song_slots`, `transport_buttons`, `volume_box`; `arrange::volume_across`. Tests: `the_bar_stands_on_one_gap_scale` (as it comes and arranged, to half a pixel), `the_song_reads_heart_add_cover_words_on_the_bar_scale`, `a_bar_arranged_by_round_179_keeps_its_order` (a round 179 arrangement reads and keeps its order).
- **The seek bar's waveform holds still while the song plays**: a bar once settled (it and the bars evened out with it heard) keeps its height and colour; before, every bar grew, shrank and changed colour as the scale followed what had been heard so far. Only the few bars at the front of what is heard still fill in. The waveform visualizer behind it moves as before. Code: `waveform::Wave::held_sections`, `widgets::wave_slider`. Tests: `bars_heard_before_hold_still_as_the_song_goes_on`, `the_seek_waveform_holds_still_while_playing_at_her_settings` (her settings, waveform at the centre and at the left; fails without the fix).
- **Waveform place Left stands right after the song's words**: a group gap, the elapsed time, then the waveform, within the seek bar's room. Centre stays the default. Code: `player_bar::seek_fit`, `SeekRoom::after`. Test: `the_small_waveform_stands_where_chosen`.
- **Beside the cover: where the song plays from, then title, album and artists**: the queue's "Now playing from" line on top, alone, clickable to that page; a larger gap; then the title, the album (opens the album) and the artists close together. In a shorter bar the lines move sideways while they fit whole (where it plays from beside the title, the album after the artists as "artist · album"), else where it plays from goes first, then the album; the title and the artists always stay, nothing is cut or overlaps. Settings, Look, Play bar, Lines beside the cover: Playing from and Album, both on by default. Code: `player_bar::words_plan`, `WordsPlan`, `from_words_line`, `words_sizes`; `arrange::song_lines_checklist`; `settings::player_bar_from`, `player_bar_album`. Tests: `the_song_lines_stand_one_and_three_and_give_way_in_order`, `the_song_lines_beside_the_cover_fit_from_least_to_most` (72, 153.25 and 320 points; clicks and switches).
- Not done: the percent box keeps room for "100": with a two-digit volume and a part arranged after the box, that part stands G plus the unused room past the "%". Vertical gaps between the lines are set by their fonts' line heights, not measured in pixels.

### Folder pictures, 30 December 2026 (round 182)

- **A folder can have a picture of your own**: right-click a folder (its row or card in the Library, or its node on a map) and choose **Picture…**, then a JPEG or PNG image; **Remove picture** shows once it has one. Both are there whether or not the tree may change, as Color… is. The picture is made at most 512 pixels on its longer side and kept as PNG on this computer only, in the state folder's `folder-pictures/`; it is never uploaded or sent anywhere. Code: `src/folder_pictures.rs`, `Action::ChooseFolderPicture`, `Action::RemoveFolderPicture`, `Command::ChooseFolderPicture`, `Event::FolderPictureChosen`.
- **Where it shows**: in the icon's place on the folder's row (with the colour bar kept), filling the folder's card in the grid (its colour, if it has one, as a bar at the edge, as a playlist's), in the node's own shape in Tree (ringed in its colour, so a coloured folder shows its picture where its branches meet), and faintly (45 percent) inside its circle in Circles, under what it holds. A folder with no picture is drawn exactly as before. Code: `widgets::paint_picture`, `sidebar::picture_menu`, `PICTURE_IN_CIRCLE`.
- **It belongs to the folder's id**: renaming or moving the folder keeps it, and removing the folder keeps the picture's file, so Undo of the removal brings it back with the folder. A removed folder's picture file is not cleaned up later.
- **Undo**: setting or removing a picture is one step (`UndoStep::Picture`), with Undo in its notice. The picture it replaced or removed is kept aside in `folder-pictures/kept/` while an Undo or Redo step can bring it back, and deleted once none can; what an earlier run kept aside is deleted at start, as Undo starts empty.
- **Files are written off the UI thread**, in order, on a thread of their own; the picture shows at once. File paths and folder ids are not logged.
- **Phones**: a picture is drawn where there is one, but Picture… is not offered on Android, which has no file chooser.
- **Demo mode**: works with the demo's folders, so pictures of it can be made.
- Tests: `a_folder_picture_is_one_step_for_undo_and_its_file_follows`, `folder_pictures_are_offered_and_drawn_in_the_list_grid_and_map`, and those in `folder_pictures::tests`.
- **Playing from after a restart**: a paused song brought back by a restart names the playlist (or album, and so on) it was started from again, in the play bar and the queue, even when Spotify's last state has the song without it, until something plays live (which names only what Spotify reports); a later save keeps that source for Play instead of forgetting it. A song then started on its own names nothing, as before. Code: `App::shown_context_uri`, `on_now_playing_changed`. Test: `a_paused_song_after_a_restart_still_says_where_it_plays_from`.

### Sleep timer under the mute tile, 30 December 2026 (round 183)

- **On a computer's play bar the sleep timer's moon stands under the mute tile**, the same size, the two one stack centred where the mute tile stood, a gap of 8 points (the bar's g) between their edges and at least as much clear above and below. The bar keeps its height: in a bar too short for two 36-point tiles (under 96 points) both tiles shrink together, to 24 points at the least height of 72; the stack keeps the mute tile's room, so the parts around it do not move. The stack goes wherever the Mute button is arranged or dropped, and in arrange mode the Mute button's outline holds both. The volume triangle and the percent box stay where they were. Code: `player_bar::desktop_volume`, `mute_stack`, `stack_size`, `stack_cells`, `STACK_GAP`, `STACK_CLEAR`; `arrange::Arranged::outlines`.
- **The moon left the top bar**, so it is never there twice; the room it kept goes to the search field. **With the Mute button hidden** (unticked in the play bar's checklist) the moon is back in the top bar, after the pane tiles and a gap, where it was. The bar is drawn before the top bar and notes the pass it drew the moon in; the top bar shows the moon only when the bar didn't, so ticking or unticking the Mute button while arranging never gives a frame with two moons or none. A window narrow enough for the stacked bar keeps the moon beside the mute tile in the bar, as before. The phone is unchanged, its one-row bar too (landscape, a tablet): the mute tile as it was and the moon in the top bar, its menu opening as it did. Code: `player_bar::moon_drawn`, `mark_moon`, `moon_under_mute`, `topbar::show`.
- **The moon keeps its menu, its "Stops in N minutes" / "Stops after this song" tip and its lit state**, and stays usable while the device keeps its volume fixed (the rest of the volume is greyed). Its menu now opens beside it away from the nearest window edges: above it in the play bar, below it in the top bar. Code: `player_bar::sleep_tile`, `widgets::beside_align`.
- Tests: `the_moon_stands_under_the_mute_tile` (her bar at 0.8 pixels a point, 153.25 points, waveform left and centred, drawn edges to half a pixel; 72, 112 and 320 points at 1280, 900 and 760 wide, clear of the bar's other controls; a device keeping its own volume; Mute hidden; arranged as it comes, moved and dropped at 72, 112 and 320, Escape still ends arranging; Mute unticked and ticked in the checklist, one moon on every frame; the stacked bar at 599 and 411; a phone's one-row bar at 1280 and 900, the moon in the top bar); `the_player_bar_controls_never_overlap` and `the_pane_tiles_follow_the_field_and_the_rest_keep_right` now expect the moon in the play bar (the latter with Mute hidden for the top bar's moon).
- Not done: below 96 points tall the smaller tiles stand in the 36-point room, so the gaps beside the stack are up to 6 points wider than the bar's g there.

### Editing lyrics by hand, part 1, 30 December 2026 (round 184)

- **A pencil on the lyrics pane's top bar opens the lyrics for editing** (tooltip "Edit lyrics"); Done closes it. The bar then reads Lyrics, then Undo, Show original, Reset and Done (the filled accent pill), on a second row in a narrow pane; the pop-out window has the same bar. Each line is a monospace time box (right-aligned) and its words; the line with the caret is outlined in the accent on a faint accent ground; a changed line says "edited", small and faint, at its right; "+ new line (Enter)" ends the list. Code: `ui::lyrics_edit` (`bar`, `pill`, `editor`, `row`), `ui::lyrics::edit_header`, `pencil_button`.
- **Typing**: a click puts the caret at the letter; every change is kept at once. Enter splits a line: the new line's time is halfway between the line's own time and the next one's (to the hundredth) when both are good times, else empty. Enter at a line's very start puts an empty line above it. Backspace at a line's start joins it to the line above, Delete at its end joins the next line, a space between their words; Up and Down go to the line above or below at about the same letter. A line left empty goes when the caret leaves it (Undo brings it back). Pasted lines become lines of their own, blank ones left out. Undo (the button, Ctrl+Z) and Redo (Ctrl+Y, Ctrl+Shift+Z) walk every change made to the song's lyrics while it is on show, keys typed in one box being one step; Library undo is left alone. Player shortcuts do nothing while a box has the caret; Escape leaves the line, not the editor. Code: `lyrics_edit::Session` (`set_text`, `set_time`, `join_above`, `join_below`, `left`, `undo`, `redo`), `ui::lyrics_edit::keys`, `ui::keys::handle`.
- **Times** are typed as 1:23, 1:23.45, 83.4, 83 or 1:02:03.5 (a comma for the point and [brackets] are fine too). An empty box is no time. A time that can't be right is kept exactly as typed, shown red with why ("not a time", "past the song's end", "time before the line above", "time after the line below"), and not followed: a line without a good time shows with the next good one. Out of order, the longest run of times in order is kept and the others marked. Lyrics with every line timed are followed as before; lyrics with no times stay plain lyrics. Code: `lyrics_edit::parse_time`, `format_time`, `check_times`, `Record::lyrics_of`.
- **Add lyrics**: with none found (or an instrumental), a button under the words opens the editor on one empty line.
- **Double click a line** of the pane to edit it with the caret at that letter. A single click still seeks, but only once a double click can no longer follow it: egui's double-click time, 0.3 seconds, so the first click of a double click never seeks. From the keyboard or a screen reader, and in full screen (which has no editing), a click seeks at once. Code: `ui::lyrics::contents`, `seek_when_due`, `App::lyrics_seek_due`.
- **While editing nothing scrolls by itself**; Done follows the song again.
- **Show original** shows the lyrics as they were found, to read only (the button then reads Show edit). **Reset** asks once, then puts them back; Undo brings the edit back. With an edit on show, "Edited" stands by the pane's title.
- **An edit wins everywhere**: the pane, the pop-out, full screen, karaoke fill and word pace (lines not changed keep their word times), the game and the phone all read the edit. Fetched lyrics and the lyrics cache never replace it, and a song with an edit isn't asked for at all. The editor itself is computer-only: the phone's pane has no pencil or Add lyrics, nor does anything while Vacuum is on (the editor shows the real words) or for a podcast.
- **Kept on this computer only**, apart from the lyrics cache, never sent anywhere (there is no submit yet): one plain JSON file per song in the state folder's `lyrics-edits` (named by a hash of the song's URI, a local file's by its local key), holding the lines as typed, the song's length, and the original with where it came from (file, Spotify, LRCLIB) and when, for a later submit or .lrc export. Written atomically on the writer thread; read at most 4 MB; a file that can't be read is renamed `.broken` and ignored, and one from a later format is left alone. The demo keeps edits in memory. Code: `lyrics_edit::Store`, `Record`, `read_record`, `App::lyrics_edit_changed`, `request_lyrics`, `found_lyrics`; `backend::fetch_lyrics` now says where lyrics came from (`lyrics::Source`).
- Tests: `lyrics_edit::tests` (times read and refused, bad times kept and not followed, untimed lyrics, split/join/undo/redo, Enter at the start, typing as one step, emptied lines, pastes, Reset and undo, word times kept, storage round trip with a broken, a later and an oversized file, local keys); `app::tests::an_edit_of_lyrics_wins_over_fetched_ones_and_is_kept`; in `demo::tests` `a_double_click_on_a_lyric_edits_it_at_that_letter_without_seeking`, `a_single_click_on_a_lyric_still_seeks_after_the_double_click_time`, `typing_a_lyric_keeps_the_keys_to_the_editor`, `the_lyrics_editor_never_scrolls_with_the_song_and_done_follows_it_again`, `lyrics_reset_asks_first_and_undoes_and_show_original_only_shows`, `add_lyrics_starts_one_empty_line_and_a_paste_becomes_lines`.
- Next (rounds 185 and 186): a marker on the seek bar, tap timing and nudges; .lrc export and import, a list of songs without lyrics and "next one". The editor changes song with the song: the edit is kept, its undo history is not.

### Editing lyrics by hand, part 2: timing lines, 30 December 2026 (round 185)

- **The chosen line's marker on the seek bar.** While editing, the line with the caret (or the last one chosen) that has a good time has a marker on the seek bar, plain or waveform: an upright accent line and a diamond (surface-filled, accent when held), with the line's time in a white box above it, in the time box's own format. It is not the play head. Faint grey marks stand at the lines above and below. Dragging the marker moves the line's time every frame, the marker's number and the line's time box together, to the hundredth; it stops a tenth of a second short of the lines above and below, and at the song's start and end. The whole drag is one step of Undo, kept when let go. A time typed in the box moves the marker. Dragging the marker never seeks; a click or drag on the seek bar away from the marker seeks as before and never moves it (the marker only owns its own diamond and box). The seek bar's hover time gives way while the marker is held (the frame it is let go included) and wherever it would sit on the marker's own time, so one number shows there, not two. The marker hides while tapping, while the original is shown, and when the song playing isn't the one being edited. Screen readers get it as a slider, "Line's time". Code: `player_bar::lyrics_marker`, `App::lyrics_marker_line`, `lyrics_edit::Session::time_range`, `begin_drag`, `move_time`.
- **Letting go plays from just before.** A new setting under Lyrics, on by default, "Play from a line's new time after moving it": letting go of the marker goes to 1.5 seconds before the line's new time. A paused song stays paused; it never starts playback. Code: `Settings::lyrics_play_from_moved`, `PLAY_BEFORE_MS`.
- **Nudges.** With a line chosen and the caret not in its words, Alt+Left and Alt+Right move its time a tenth of a second earlier or later, Shift+Alt a hundredth; each press is one step of Undo, stopping short of the neighbours as a drag does. (Alt+Left and Alt+Right are Back and Forward otherwise.) A time box's right-click menu has, after Cut, Copy, Paste and Select all, Set to now (the song's position), Earlier 0.1 s, Later 0.1 s, and Shift all from here..., which asks for an amount in seconds (+0.5, -1.2) and moves that line's time and every later good time together, as one step, never below 0:00. Code: `Session::nudge`, `set_to_now`, `shift_all`, `lyrics_edit::parse_shift`, `ui::lyrics_edit::time_menu`, `shift_all`, `widgets::text_edit_with_menu`, `ui::keys::handle` (Shift+Left and Right, the seeks, leave Shift+Alt to the nudges).
- **Tap timing**, a new button on the editor's bar. The chosen line (or the first) is next, outlined; a hint says "Tapping: press T as each line starts. Backspace steps back, Esc stops." with a Back button. Each T gives the next line the song's position and goes on to the line after it; Backspace (or Back) takes the last tap back; a double click on a line makes it next; Esc or the button again stops. The editor follows the next line; the words can't be changed meanwhile. T while the song isn't playing (or another song plays) does nothing. Space and the other player keys work as ever. The whole run is one step of Undo; tapped lines are marked "edited". The tap key is T, not Space, which plays and pauses. Code: `Session::start_tapping`, `tap`, `tap_back`, `tap_next`, `stop_tapping`, `ui::lyrics_edit::tap_hint`, `TAP_KEY`.
- **Untimed lines among timed ones** (left empty or bad, or added after the last timed line) are shown in their place and never lit; they are never given the song's end. A line is lit from its own good time until the next good time. Code: `lyrics::Lyrics::active_line`, `lyrics_edit::Record::lyrics_of`.
- Computer only, as the rest of the editor; the editor's bar is wider (430 points) for Tap timing. Fixed: in a pane too narrow for the bar on one row, its wrapping rows took the pane's whole height, the buttons centred in it and the lines pushed out of sight; the rows are now only as tall as they are (`ui::lyrics::edit_header`).
- Tests: in `lyrics_edit::tests` `a_moved_time_stops_short_of_its_neighbours_the_start_and_the_end`, `one_drag_is_one_step_and_each_nudge_is_one`, `set_to_now_times_a_line_with_or_without_a_time`, `shift_all_moves_every_time_from_a_line_on_together`, `a_tap_run_times_line_after_line_and_is_one_step`, `untimed_lines_in_an_edit_are_shown_but_never_lit_or_given_the_end`; `lyrics::tests::untimed_lines_in_timed_lyrics_are_never_lit`; `app::tests::playing_from_a_moved_lines_time_is_on_until_turned_off`; in `demo::tests` `the_line_marker_moves_its_time_live_and_never_seeks`, `the_line_marker_stops_short_of_its_neighbours_and_the_song`, `the_line_marker_works_on_the_waveform_seek_bar`, `the_seek_bar_seeks_and_a_typed_time_moves_the_marker`, `letting_go_of_the_marker_plays_from_just_before_the_new_time`, `nudges_and_the_time_box_menu_move_a_lines_time`, `tap_timing_times_line_after_line_as_the_song_plays`, `tapping_follows_the_line_to_tap_and_plain_editing_does_not`.

### Editing lyrics by hand, part 3: .lrc files, songs without lyrics or timing, Next one, 30 December 2026 (round 186)

- **Export .lrc…** and **Import .lrc…** are in a new More menu (⋯) at the right end of the editor's top bar, in the pane and the pop-out. The pane's normal top bar has no menu, so Export is only there while editing. Both use the system's file window (rfd, as the other file windows do). Code: `ui::lyrics_edit::more_menu`, `App::export_lyrics`, `import_lyrics`, `backend::Backend::save_lyrics_file`, `read_lyrics_file`, `Command::SaveLyricsFile`, `ReadLyricsFile`.
- **Export** saves what the editor shows (the original while Show original is on, else the edit, or the original when nothing is edited) as standard LRC: `[ti:]`, `[ar:]`, `[al:]` and `[length:m:ss]` from the song when it is the one playing (brackets in them become round ones), then `[mm:ss.xx]text` for each timed line (`[mm:ss.xxx]` when the time has a thousandth, so it reads back the same), untimed lines as plain text, an untimed blank line left out (a timed empty line stays, as a pause). UTF-8 without a byte order mark, LF line ends. A line without a usable time is saved untimed. The file is named after the song's title, made safe for Windows (no `<>:"/\|?*` or control characters; no reserved name before the first dot, spaces before it left out, in any case: CON, PRN, AUX, NUL, COM0–9, LPT0–9 and COM¹²³/LPT¹²³ get a `_` after them, as in `nul_.live.lrc`; no trailing dots or spaces; 120 characters at most before `.lrc`; "lyrics" when nothing is left). Notices: "Lyrics saved", "Could not save the lyrics", "There are no lyrics to export". Code: `lrc::export`, `lrc::file_name`, `lrc::Tags`.
- **Import** (editing only) replaces the edit's lines with the file's, as one step of Undo (Redo brings them again); the original stays, so Show original and Reset still give it. A line with the words of an original line (the next such one, in order) counts as coming from it, so lines the file left as they were aren't marked edited. Read generously: `[mm:ss]`, `[m:ss]`, `.x`, `.xx`, `.xxx`, `[mm:ss:xx]`, several times on one line (a line each, sorted; an untimed line stays after the timed line before it), `[offset:±ms]` applied (positive means earlier, as LRC has it; one past a day either way is left out), the tags LRC defines (`ti ar al au by offset length re ve tool la id #`, on a line alone, a value with brackets in it too) ignored, `<mm:ss.xx>` word times stripped (in one pass: a `<` looks only a word time's length ahead), a file without times read as lyrics without timing. Three numbers without a fraction, `[a:b:c]`, are always minutes, seconds and hundredths; hours are read only with a fraction, `[h:mm:ss.xx]`. Any other bracket at a line's start that isn't a time, such as `[Chorus]` or `[Bridge: both]`, is part of the words and is written back as it was. UTF-8 with or without a mark, UTF-16 with a mark, CRLF or LF; anything else is read as Windows-1252 (the Western encoding older Windows tools wrote; `encoding_rs`, already in the tree through symphonia-metadata, now a direct dependency) unless that gives control characters, and the notice says so: "Lyrics imported. The file isn't UTF-8, so it was read as Western (Windows-1252) text. Undo takes them back." Other legacy encodings (Shift-JIS, GBK, …) can't be told from Windows-1252 without a detector, which the app doesn't have: such a file imports as mojibake, and Undo takes it back. **Limits**: 1 MiB a file, 64 times on a line, 4,096 characters a line, 5,000 lines (each time of a line counted), 1 MiB of words in all (a line's words counted once for each of its times): past any of them the file is "too large to be lyrics" and is refused before its lines are copied. An import whose edit would be larger than the edit store keeps (4 MiB, `lyrics_edit::Store::save`) is refused the same way up front, changing nothing, rather than shown and never kept (`Session::fits`). A time that can't be right (61 seconds, before the start after an offset, past the song's end, out of order) is kept as written and marked red by the editor, never changed. A file that isn't text, has no lyrics, or is over 1 MiB changes nothing and says why in one line ("That file isn't lyrics: it isn't text", "That file has no lyrics in it", "That file is too large to be lyrics", "Could not read that file"); a file that arrives after the editor closed is left ("The editor was closed, so nothing was imported"). Success: "Lyrics imported. Undo takes them back." Code: `lrc::parse`, `lrc::ImportError`, `lyrics_edit::Session::import`, `App::lyrics_file_read`.
- **Dropping an .lrc file** on the window while the editor is open imports it the same way (pane and pop-out). Code: `ui::lyrics::dropped_lrc`, `App::import_dropped_lyrics`, `Backend::read_dropped_lyrics_file`.
- **Songs without lyrics or timing**: a playlist's filter row has a new button left of the order menu (a microphone, "Lyrics" while off, the choice in the accent while on): All songs, No lyrics or no timing, No lyrics, No timing, Not checked yet, each with its count while on, and a note that nothing is looked up. While on, a line under the playlist's buttons says "No lyrics 12 · No timing 40 · Not checked yet 900", and only the songs in the choice are shown, in the playlist's current order (custom order or a sort, and the search filter, still apply). The rest of the playlist loads, as for a sort; its rows show as a search's do (playlist positions kept as row numbers, no dragging to reorder), and play as shown. One playlist at a time, for this run; computer only. Code: `ui::collection::lyrics_gap_menu`, `lyrics_gap_counts`, `gap_label`, `prepare_table_view` (`TableCache::gap`, `gap_counts`), `App::set_lyrics_gap`, `lyrics_gap_on`, `whole_playlist_shown`.
- **What a song has is known only from this computer**: its edit (an edited song counts as what the edit holds, so giving it times takes it out of "No timing"; an edit put back counts as the answer it was begun from), else Spotify's cached answer (`spotify-v2-`, then the older `spotify-`), else LRCLIB's cached answer for the song's artist, title, album and length; a cached "none" is No lyrics, except one in the older `spotify-` file, which the app asks again and so counts as Not checked yet. A cached answer the app would ask again once it is old (30 days, `lyrics::CACHE_LIFETIME`) still counts as what it says until it does, as that is what the app shows. Lyrics that are instrumental count as timed (nothing to do); any timed line counts as timed. A song never looked up is Not checked yet. The files are only read, on a background thread, once per song a run, when the filter is on and the playlist's rows change; lyrics that arrive and edits made since are learnt as they happen. **Nothing is looked up for the filter**: no lyrics request, no LRCLIB request, nothing in bulk or in the background. A local file's own embedded lyrics aren't in the cache, so it is known only from LRCLIB's cache or once it has played this run. The demo reads nothing. Code: `lyrics_gaps` (`Have`, `Gap`, `Counts`, `known`, `scan`, `Known`), `lyrics::cache_path`, `lyrics::kept`, `lyrics_edit::path_in`, `peek`, `Command::ReadLyricsKnown`, `Event::LyricsKnown`, `App::read_lyrics_known`.
- **Next one**: while the filter is on and the song playing is one of the playlist's, a Next one pill is in the lyrics pane's top bar (beside the pencil, or on a row of its own when narrow), in the editor's bar (left of Tap timing) and in the pop-out. It plays the next song after this one, in the order the playlist is shown in, that is still in the filter, worked out at the press (songs fixed since are passed over), the normal way (`Action::PlayFromRow` with the filter's songs from there on as what plays next). A song the playlist holds more than once goes on from the copy playing: the one Next one played, else the row it was started from (`PlayedRow`, its server position or its copy in a view), else the first; another copy of the song playing is never the next one. If the editor was open it stays open on this song until the next one starts, then closes and opens on that song once its lyrics are in (up to 30 seconds; not if another song plays meanwhile, nor if the editor is closed by hand before the song changes). After the last one, "That was the last one in the filter" and nothing plays; it never wraps. While the playlist's rows are still loading, or what their lyrics are is still being read, it says "The playlist is still loading. Try Next one again in a moment." instead. It shows just when it can act: hidden with the filter off, on the phone, and when the song playing isn't one of the rows the playlist's search shows. Code: `App::next_one`, `NextOne`, `next_one_shown`, `press_next_one`, `open_next_lyrics_editor`, `ui::lyrics_edit::next_one_pill`, `ui::lyrics::next_one_button`.
- **A selection holds only while its rows show the same songs**: the lyrics filter can put other songs in the same rows (another choice, or a song leaving the filter as another joins), so which songs the rows show is part of the view a selection belongs to (`TableCache::rows_key`), and Delete, Cut and the row menu never act on a song that wasn't picked. While the rows show the same songs, the selection stays.
- Not in this round: looking songs up in a paced "check these" pass, automatic timing, submitting or uploading lyrics.
- Tests: in `lrc::tests` `written_lyrics_read_back_the_same`, `every_form_of_time_is_read`, `several_times_on_a_line_are_a_line_each_in_order`, `an_offset_moves_every_time_either_way`, `word_times_go_and_the_file_s_own_tags_are_left_out`, `a_file_without_times_is_lyrics_without_timing`, `impossible_times_are_kept_as_written_to_be_marked`, `a_bad_file_is_refused`, `a_file_past_the_limits_is_too_large`, `file_names_are_safe_on_windows`; in `lyrics_edit::tests` `an_import_is_one_step_and_reset_still_gives_the_original`, `an_import_too_large_to_keep_changes_nothing`; `ui::collection::tests::delete_after_the_lyrics_filter_changes_never_removes_an_unpicked_song`; in `lyrics_gaps::tests` `what_a_song_has_is_read_from_the_cache_and_its_edit`, `the_groups_and_their_counts`; in `app::tests` `an_lrc_file_is_imported_as_one_step_and_a_bad_one_changes_nothing`, `the_lyrics_filter_counts_from_this_computer_and_asks_for_nothing` (asserts on the backend's log of lyrics requests), `next_one_plays_the_next_song_still_in_the_filter`, `next_one_goes_on_from_the_copy_playing_and_shows_only_when_it_can`; pictures from `demo::tests::dump_the_lyrics_filter`.

### Playlist writes take only what was picked, 30 December 2026 (round 187)

- **Removing picked rows never takes copies that were not picked.** By URI, Spotify removes every copy of a song in the playlist. Picked rows whose positions the loaded rows confirm (the row at that position, counted from where the loaded rows start, holds the song) are now removed one by one by position, also when the rows load as a window further down, and also when the song shows once but the playlist is not loaded to its end, since another copy may sit outside what is loaded. By URI is kept only where it takes exactly what was asked: a playlist loaded whole that holds the song once, and a removal of songs as such with no rows picked (the playlists checklist, taking back a fresh add, retrying a by-URI removal). Picked rows the loaded rows no longer confirm (reloaded in between), where another copy may sit, are refused with a notice, "The playlist changed meanwhile, so nothing was removed. Check it and try again.", and nothing is sent; the rows on screen are then the current ones, so trying again works. Before, a window further down or an unconfirmed row went by URI. A row's count of copies before it (`RemovedRow::copy`, which the session's by-index removal falls back on when a row moved) is now `None` for a window further down, where it can't be known, so such a row is refused there rather than guessed. Code: `App::removal_route`, `App::remove_playlist_rows` (positions are the playlist's; the loaded rows are found from `base_offset`), `session_reads::removal_indices`.
- **A drag-move, or Move up / Move down, carries the song it moves** (`Action::MoveInPlaylist::uri`). If the row it began from holds another song by the time it is made (a reload or a reorder while dragging), nothing is sent and a notice says "The playlist changed meanwhile, so the song was not moved. Try again."
- Tests: in `app::tests` `a_picked_copy_in_a_window_further_down_is_removed_by_its_row`, `a_picked_song_of_a_partly_loaded_playlist_is_removed_by_its_row`, `a_picked_row_that_no_longer_holds_its_song_removes_nothing`, `a_move_whose_row_now_holds_another_song_moves_nothing`; `removing_without_a_repeated_known_row_still_removes_by_uri` no longer expects an unconfirmed row of a repeated song to go by URI.
- Review fixes: picked rows are placed among the rows of their song and date before a refused add's rows are dropped, and found again after, so the row below a picked one is never taken instead; one that can't be told apart any more is refused with the notice (`App::picked_row_anchors`, `App::anchored_positions`; test `a_refused_add_picked_with_other_rows_leaves_their_neighbours`). `App::row_sync` takes the row's position in the playlist and counts from where the loaded rows start, so the picked copy dims in a window too. A move whose slot lies past the playlist's end sends nothing.
- The two notices are in the template and translated in every catalog.

### Still open

- Soloist, not verified here: whether Spotify's Soloist player shows the
  playing song to the system's media controls while Vacuum or the game
  hides it. Until checked, use the built-in player with Vacuum or the game.

- Sirensong, not verified here: the Linux packaging tests, the MSI and Inno
  Setup builds, and macOS. A Mac build of the fork would still take
  upstream updates (the updater matches its bundle), and the Homebrew cask's
  clean-up paths still list only Spotifast's folders.

- Guessing game: with Vacuum off and the game showing stand-ins, the gate is
  built at each round and let go at each reveal, learning the library again
  each time; a blanked game, and any game with Vacuum on, do not. An Honor
  round revealed but not moved past is lost if the app quits, and shuffle
  stays off if the app quits mid-game. A song librespot skips as unplayable
  stays to be played, so Continue the game offers it again.

- Playlist verdicts are not kept between runs; a playlist judged about a
  person from its songs is judged again from its title next time.
- Spotify's own format for its playlists (artist mixes, charts) is not read,
  so rule 0 of the extension's judgement does not apply; the title rules
  catch the same mixes by their titles.
- Save as playlist on a radio, and Save queue as playlist, name the new
  playlist after the real station or date. It is then your own playlist,
  which keeps its title unless Replace my own playlists is on.
- Edit details on your own playlist shows its real name, description and
  cover, even with Replace my own playlists on, as editing needs them.
- The app shows no artist biographies, so Hide artist descriptions has
  nothing to hide yet; it is kept for parity and for when it does.
- Accent colours from covers are off while Vacuum is on: reading them from
  a real cover would tell of it.
- A grader's report (29 October 2026) found leaks the first leak scan
  missed; all fixed, and the scan now also visits Settings, a wide window
  (Added by), the Add to playlist list and a search by stand-in.
