//! The phone's layout: listening activity, the devices list, the two panes
//! (pane 1, where the app opens, and pane 2, which starts at the Library) and the lyrics and queue fill the
//! screen between the top bar and the player bar, one at a time (two side
//! by side on a wide screen), and a swipe moves between them. The two panes
//! are equals: either shows any page, and what one opens stays in it. The player bar stays under every pane, so it
//! is the phone's mini player.
//!
//! A swipe starts anywhere on the panes, or on the row of pane icons above
//! the player bar, once the finger goes sideways; the pane follows the
//! finger. What scrolls sideways itself (a shelf of cards, a row of chips,
//! a slider, the map) keeps its own drags ([`keeps_sideways`]), and so does
//! what moves up and down. Android keeps the very edge for its Back gesture.
//! Back first closes what is open over the panes (a menu, a dialog, the
//! devices list, full-screen lyrics), the way Escape does on a computer.
//! Then it goes to the page, then to the system. On the Library pane
//! with a page in it, Back first goes back through that page's history,
//! then shows the Library again.
//!
//! The side panels' flags (`show_queue_panel` and the others) follow the
//! pane on screen, through the same actions as their buttons, so the queue,
//! the lyrics and the friends still load when their pane comes up. A button
//! that opens a panel brings its pane, and a link to a page brings the page.
//! A page opened in the Library's pane brings that pane.

use egui::{Context, Id, Key, Modifiers, Pos2, Rect, Sense, Ui, UiBuilder, Vec2, pos2, vec2};

use crate::app::App;
use crate::model::{Action, Page};

use super::pager::Pager;

/// The panes. `Page` is pane 1, where the app opens; `Library` is pane 2,
/// the Library that can hold a page of its own. The two are equals: either
/// shows any page, and what one opens stays in it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Pane {
    Library,
    Page,
    Queue,
    Lyrics,
    Friends,
    Devices,
}

/// Left to right by default: listening activity, devices, pane 1, pane 2,
/// lyrics, the queue. Settings can change the order and hide any but pane 1.
const PANES: [Pane; 6] = [
    Pane::Friends,
    Pane::Devices,
    Pane::Page,
    Pane::Library,
    Pane::Lyrics,
    Pane::Queue,
];

/// Pane 1 in the default order.
#[cfg(test)]
const HOME: usize = 2;

impl Pane {
    /// The pane's name in the settings file.
    fn key(self) -> &'static str {
        match self {
            Pane::Friends => "activity",
            Pane::Devices => "devices",
            Pane::Page => "menu1",
            Pane::Library => "menu2",
            Pane::Lyrics => "lyrics",
            Pane::Queue => "queue",
        }
    }

    fn from_key(key: &str) -> Option<Self> {
        PANES.into_iter().find(|pane| pane.key() == key)
    }

    /// The pane's name in Settings. In English only for now, as the rest of
    /// the phone's own words.
    fn name(self) -> &'static str {
        match self {
            Pane::Friends => "Listening activity",
            Pane::Devices => "Devices",
            Pane::Page => "Pane 1",
            Pane::Library => "Pane 2",
            Pane::Lyrics => "Lyrics",
            Pane::Queue => "Queue",
        }
    }
}

/// The panes shown, left to right, from the setting: the default order when
/// it names none. Names it doesn't know, and a second mention, are skipped;
/// pane 1 is always shown, first if the setting leaves it out.
fn order(setting: &[String]) -> Vec<Pane> {
    let mut panes: Vec<Pane> = Vec::new();
    for pane in setting.iter().filter_map(|key| Pane::from_key(key)) {
        if !panes.contains(&pane) {
            panes.push(pane);
        }
    }
    if panes.is_empty() {
        return PANES.to_vec();
    }
    if !panes.contains(&Pane::Page) {
        panes.insert(0, Pane::Page);
    }
    panes
}

/// Whether Settings hide the pane of side panel `panel` (pane 2 for the
/// Library) on this phone. Nothing offers such a panel then: its pane can't
/// come, so a tap on it would seem to do nothing.
pub(crate) fn hides(app: &App, panel: crate::settings::SidePanel) -> bool {
    enabled() && hidden(&app.settings.phone_panes, panel)
}

fn hidden(setting: &[String], panel: crate::settings::SidePanel) -> bool {
    use crate::settings::SidePanel;
    let pane = match panel {
        SidePanel::Library => Pane::Library,
        SidePanel::Queue => Pane::Queue,
        SidePanel::Lyrics => Pane::Lyrics,
        SidePanel::Friends => Pane::Friends,
    };
    !order(setting).contains(&pane)
}

/// Show the pane at `i` in the order, without moving if it's on screen.
fn bring(state: &mut State, i: usize, width: f32) {
    let left = state.pager.pane();
    if !(left..left + state.slots).contains(&i) {
        state
            .pager
            .go_to(i.min(state.order.len() - state.slots), width);
    }
    state.place = state.order[i];
}

/// Whether the pane named `key` in the settings file is shown.
pub(crate) fn shown(app: &App, key: &str) -> bool {
    Pane::from_key(key).is_some_and(|pane| order(&app.settings.phone_panes).contains(&pane))
}

/// Brings the pane named `key` into view the next time the panes draw,
/// for what opens a pane from over them, such as the Now Playing sheet.
pub(crate) fn bring_soon(ctx: &Context, key: &'static str) {
    ctx.data_mut(|data| data.insert_temp(Id::new(WANTED), key));
}

/// Where `pane` is in `order`.
fn place(order: &[Pane], pane: Pane) -> Option<usize> {
    order.iter().position(|&p| p == pane)
}

/// The rows in Settings that order the panes and show or hide them: the
/// shown ones in their order, then the hidden ones. Returns whether the
/// setting changed.
pub(crate) fn order_editor(app: &mut App, ui: &mut Ui) -> bool {
    use crate::theme::Icon;
    let palette = app.palette;
    let shown = order(&app.settings.phone_panes);
    let hidden: Vec<Pane> = PANES
        .into_iter()
        .filter(|pane| !shown.contains(pane))
        .collect();
    let mut changed = false;
    ui.horizontal(|ui| {
        ui.set_min_height(36.0);
        ui.label(egui::RichText::new("Two panes on a wide screen").color(palette.text));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let two = &mut app.settings.phone_two_panes;
            changed |= crate::ui::widgets::switch(ui, &palette, "Two panes on a wide screen", two)
                .changed();
        });
    });
    let mut next = shown.clone();
    for (row, &pane) in shown.iter().chain(&hidden).enumerate() {
        let on = row < shown.len();
        ui.horizontal(|ui| {
            ui.set_min_height(36.0);
            crate::theme::icon(
                ui,
                pane.icon(),
                ICON_SIZE,
                if on { palette.text } else { palette.dim },
            );
            ui.label(egui::RichText::new(pane.name()).color(if on {
                palette.text
            } else {
                palette.dim
            }));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if pane != Pane::Page {
                    let mut showing = on;
                    if crate::ui::widgets::switch(ui, &palette, pane.name(), &mut showing).changed()
                    {
                        if showing {
                            next.push(pane);
                        } else {
                            next.retain(|&p| p != pane);
                        }
                    }
                }
                if on {
                    if row + 1 < shown.len()
                        && crate::theme::icon_button(
                            ui,
                            Icon::ChevronDown,
                            22.0,
                            palette.dim,
                            palette.text,
                            "Move right",
                        )
                        .clicked()
                    {
                        next.swap(row, row + 1);
                    }
                    if row > 0
                        && crate::theme::icon_button(
                            ui,
                            Icon::ChevronUp,
                            22.0,
                            palette.dim,
                            palette.text,
                            "Move left",
                        )
                        .clicked()
                    {
                        next.swap(row - 1, row);
                    }
                }
            });
        });
    }
    if next == shown {
        return changed;
    }
    app.settings.phone_panes = if next == PANES {
        Vec::new()
    } else {
        next.iter().map(|pane| pane.key().to_string()).collect()
    };
    true
}

/// The narrowest panes area that shows two panes side by side, when that's
/// on: wider than any phone held upright, narrower than a tablet or an
/// unfolded phone.
const TWO_UP_WIDTH: f32 = 720.0;

/// How many panes show side by side.
fn slots(two_up: bool, width: f32, count: usize) -> usize {
    if two_up && width >= TWO_UP_WIDTH && count >= 2 {
        2
    } else {
        1
    }
}

/// The row of pane icons above the player bar.
const DOTS_HEIGHT: f32 = 40.0;
const DOT_SPACING: f32 = 48.0;
const ICON_SIZE: f32 = 20.0;

/// How far a finger moves before its way counts.
const DECIDE_DISTANCE: f32 = 8.0;

/// Where widgets that take sideways drags themselves were this pass.
const KEEPS_SIDEWAYS: &str = "phone-keeps-sideways";

const STATE: &str = "phone-panes";
const PANE_WIDTH: &str = "phone-pane-width";
const EDGE: &str = "phone-pane-edge";
const OVERLAY: &str = "phone-overlay";
const WANTED: &str = "phone-pane-wanted";

/// Whether this build lays the app out as panes.
pub(crate) fn enabled() -> bool {
    #[cfg(test)]
    if TEST_PANES.with(std::cell::Cell::get) {
        return true;
    }
    cfg!(target_os = "android")
}

#[cfg(test)]
thread_local! {
    /// A test lays the app out as a phone's panes on this thread.
    pub(crate) static TEST_PANES: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// The side panels' flags.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Flags {
    queue: bool,
    lyrics: bool,
    friends: bool,
}

impl Flags {
    fn of(app: &App) -> Self {
        Self {
            queue: app.show_queue_panel,
            lyrics: app.show_lyrics_panel,
            friends: app.show_friends_panel,
        }
    }

    /// The flags with only the panels of `panes` open.
    fn showing(panes: &[Pane]) -> Self {
        Self {
            queue: panes.contains(&Pane::Queue),
            lyrics: panes.contains(&Pane::Lyrics),
            friends: panes.contains(&Pane::Friends),
        }
    }

    fn get(self, pane: Pane) -> bool {
        match pane {
            Pane::Queue => self.queue,
            Pane::Lyrics => self.lyrics,
            Pane::Friends => self.friends,
            Pane::Library | Pane::Page | Pane::Devices => false,
        }
    }
}

const PANELS: [Pane; 3] = [Pane::Queue, Pane::Lyrics, Pane::Friends];

/// The panels someone other than this layout closed since the last frame:
/// the flags were `seen` then, this layout flipped `flipped`, and they are
/// `now` now.
fn closed_by_others(seen: Flags, flipped: Flags, now: Flags) -> impl Fn(Pane) -> bool {
    move |pane| seen.get(pane) && !now.get(pane) && !flipped.get(pane)
}

/// The pane something other than this layout asked for since the last
/// frame (see `closed_by_others`). A panel someone opened brings its pane;
/// closing a panel on screen, `in_view`, goes back to the page.
fn wanted_pane(seen: Flags, flipped: Flags, now: Flags, in_view: &[Pane]) -> Option<Pane> {
    if let Some(&opened) = PANELS
        .iter()
        .find(|&&pane| !seen.get(pane) && now.get(pane) && !flipped.get(pane))
    {
        return Some(opened);
    }
    let closed = closed_by_others(seen, flipped, now);
    in_view
        .iter()
        .any(|&pane| closed(pane))
        .then_some(Pane::Page)
}

/// The leftmost pane on screen that shows the pane at `keep` but not the one
/// at `avoid`, of `stops` with `slots` side by side; `None` if none does.
fn stop_without(keep: usize, avoid: usize, slots: usize, stops: usize) -> Option<usize> {
    (keep.saturating_sub(slots - 1)..=keep)
        .filter(|&left| left < stops)
        .find(|&left| !(left..left + slots).contains(&avoid))
}

/// The panels to flip so the flags go from `now` to `wanted`, closing
/// first: opening one panel closes the others unless they stack, and a
/// close after that would open one again.
fn flips(now: Flags, wanted: Flags) -> Vec<Pane> {
    let closes = PANELS
        .iter()
        .filter(|&&pane| now.get(pane) && !wanted.get(pane));
    let opens = PANELS
        .iter()
        .filter(|&&pane| !now.get(pane) && wanted.get(pane));
    closes.chain(opens).copied().collect()
}

/// What a finger in an edge band does.
#[derive(Debug, PartialEq, Eq)]
enum EdgeTouch {
    /// Not far enough yet to tell.
    Wait,
    /// It moves the panes.
    Swipe,
    /// It is not the panes' (it started elsewhere or went up or down).
    Leave,
}

/// A widget at `rect` scrolls or slides sideways itself: a sideways drag
/// that starts on it is its own, not the panes'. Called as it is drawn,
/// each pass.
pub(crate) fn keeps_sideways(ctx: &Context, rect: Rect) {
    ctx.data_mut(|data| {
        data.get_temp_mut_or_default::<Vec<Rect>>(Id::new(KEEPS_SIDEWAYS))
            .push(rect);
    });
}

/// A finger that went down at `origin` in `panes`, not on any of `kept`,
/// and has `moved` since.
fn edge_touch(panes: Rect, kept: &[Rect], origin: Pos2, moved: Vec2) -> EdgeTouch {
    let free = panes.contains(origin) && !kept.iter().any(|rect| rect.contains(origin));
    if !free {
        EdgeTouch::Leave
    } else if moved.length() < DECIDE_DISTANCE {
        EdgeTouch::Wait
    } else if moved.x.abs() > 2.0 * moved.y.abs() {
        EdgeTouch::Swipe
    } else {
        EdgeTouch::Leave
    }
}

/// The x of each pane's icon in a row centred on `center`.
fn dot_x(center: f32, pane: f32, count: usize) -> f32 {
    center + (pane - (count.max(1) - 1) as f32 / 2.0) * DOT_SPACING
}

/// The pane whose icon is nearest `x`.
fn nearest_dot(center: f32, x: f32, count: usize) -> usize {
    let last = (count.max(1) - 1) as f32;
    let at = (x - center) / DOT_SPACING + last / 2.0;
    at.round().clamp(0.0, last) as usize
}

/// What Back does in the app, before it leaves the app.
#[derive(Clone, Copy, Debug, PartialEq)]
enum BackStep {
    /// On the Library pane, go back a page in it.
    LibraryPage,
    /// On the Library pane at its first page, show the Library again.
    LeaveLibraryPage,
    /// On the page with rows picked, unpick them.
    Unpick,
    /// Away from the page, go to it.
    Pane,
    /// On the page, go to the one before it.
    Page,
}

/// The first of these that applies: the Library pane holding a page goes
/// back through that page's history and then shows the Library (`held` is
/// whether that page has one before it, `None` when the pane on screen holds
/// no page), a pane other than the page goes to the page, picked rows on the
/// page are unpicked, then the page goes back through its history. With
/// none, Back leaves the app.
fn back_step(on_page: bool, picking: bool, history: bool, held: Option<bool>) -> Option<BackStep> {
    if let (false, Some(held_history)) = (on_page, held) {
        Some(if held_history {
            BackStep::LibraryPage
        } else {
            BackStep::LeaveLibraryPage
        })
    } else if on_page && picking {
        Some(BackStep::Unpick)
    } else if !on_page {
        Some(BackStep::Pane)
    } else if history {
        Some(BackStep::Page)
    } else {
        None
    }
}

#[derive(Clone, Debug)]
struct State {
    /// Over the leftmost pane on screen: with two side by side it stops
    /// one before the last pane.
    pager: Pager,
    /// The panes shown, left to right, and the pager's stop for pane 1.
    order: Vec<Pane>,
    home: usize,
    /// How many panes show side by side.
    slots: usize,
    /// The pane the user is on: with two on screen, the one last asked for
    /// while both stay in view. A screen that changes shape keeps it.
    place: Pane,
    /// The panels' flags last frame, and the ones this layout flipped then.
    seen: Flags,
    flipped: Flags,
    /// The page last frame.
    page: Page,
    /// The finger now down started in an edge band but is not the panes'.
    edge_left: bool,
    /// The pass this layout last drew in.
    drawn: u64,
    /// Whether the page had one before it, as of that pass.
    history: bool,
    /// Whether the page had rows picked, as of that pass.
    picking: bool,
    /// Whether the devices list was on show last frame, and whether the
    /// Devices pane was on screen.
    devices_flag: bool,
    devices_seen: bool,
    /// The page the Library's pane held last frame.
    held_page: Option<Page>,
    /// With the Library pane on screen holding a page, whether that page had
    /// one before it, as of the pass this layout last drew in.
    held: Option<bool>,
}

/// Lays out the panes in what `ui` has left between the top bar and the
/// player bar.
pub(crate) fn show(app: &mut App, ui: &mut Ui) {
    let ctx = ui.ctx().clone();
    let id = Id::new(STATE);
    let now = Flags::of(app);
    let shown = order(&app.settings.phone_panes);
    let region = ui.available_rect_before_wrap();
    let (panes, dots_rect) = region.split_top_bottom_at_y(region.bottom() - DOTS_HEIGHT);
    let slots = slots(app.settings.phone_two_panes, panes.width(), shown.len());
    let width = (panes.width() / slots as f32).max(1.0);
    let stops = shown.len() + 1 - slots;
    let home = place(&shown, Pane::Page).unwrap_or(0).min(stops - 1);
    let mut state = ctx
        .data(|data| data.get_temp::<State>(id))
        .unwrap_or_else(|| State {
            pager: Pager::new(stops, home),
            order: shown.clone(),
            home,
            slots,
            place: Pane::Page,
            seen: now,
            flipped: Flags::default(),
            page: app.page().clone(),
            edge_left: false,
            drawn: 0,
            history: false,
            picking: false,
            held_page: app.library_pane_page().cloned(),
            held: None,
            devices_flag: false,
            devices_seen: false,
        });
    // Settings changed the panes, or the screen turned or unfolded: the
    // pane the user is on stays on screen, if still shown.
    if state.order != shown || state.slots != slots {
        state.pager = Pager::new(stops, home);
        if let Some(i) = place(&shown, state.place) {
            state.pager.jump(i.min(stops - 1));
        } else {
            // The pane the user was on is hidden now: back to pane 1.
            state.place = Pane::Page;
        }
        state.order = shown;
        state.home = home;
        state.slots = slots;
    }
    let left = state.pager.pane();
    let in_view = state.order[left..left + state.slots].to_vec();
    if let Some(i) = wanted_pane(state.seen, state.flipped, now, &in_view)
        .and_then(|pane| place(&state.order, pane))
    {
        bring(&mut state, i, width);
        // A panel closed beside the page goes out of view, or the flags
        // would open it again.
        let closed = closed_by_others(state.seen, state.flipped, now);
        let left = state.pager.pane();
        if let Some(gone) = (left..left + state.slots).find(|&j| closed(state.order[j]))
            && let Some(stop) = stop_without(i, gone, state.slots, stops)
        {
            state.pager.go_to(stop, width);
        }
    }
    if *app.page() != state.page {
        state.page = app.page().clone();
        if let Some(i) = place(&state.order, Pane::Page) {
            bring(&mut state, i, width);
        }
    }
    // On a phone the devices list is a pane: what opens it brings the pane.
    // With that pane hidden, it opens over the panes as on a computer.
    let devices = place(&state.order, Pane::Devices);
    app.devices_in_pane = devices.is_some();
    if app.show_devices
        && !state.devices_flag
        && let Some(i) = devices
    {
        bring(&mut state, i, width);
    }
    if let Some(key) = ctx.data_mut(|data| data.remove_temp::<&'static str>(Id::new(WANTED)))
        && let Some(i) = Pane::from_key(key).and_then(|pane| place(&state.order, pane))
    {
        bring(&mut state, i, width);
    }
    if app.library_pane_page() != state.held_page.as_ref() {
        state.held_page = app.library_pane_page().cloned();
        if state.held_page.is_some()
            && let Some(i) = place(&state.order, Pane::Library)
        {
            bring(&mut state, i, width);
        }
    }
    state.history = app.can_go_back();
    state.picking = app.picked_rows(app.page()).is_some();
    state.held = if state.place == Pane::Library {
        app.in_library_pane(|app| app.can_go_back())
    } else {
        None
    };
    if ctx.input_mut(|input| input.consume_key(Modifiers::NONE, Key::BrowserBack)) {
        match back_step(
            state.place == Pane::Page,
            state.picking,
            state.history,
            state.held,
        ) {
            Some(BackStep::LibraryPage) => app
                .actions
                .push(Action::InLibraryPane(Box::new(Action::Back))),
            Some(BackStep::LeaveLibraryPage) => app.actions.push(Action::LeaveLibraryPage),
            Some(BackStep::Unpick) => app.clear_picked_rows(),
            Some(BackStep::Pane) => {
                state.pager.back(width);
                state.place = Pane::Page;
            }
            Some(BackStep::Page) => app.actions.push(Action::Back),
            None => {}
        }
    }
    edge_swipe(&ctx, &mut state, panes, width);
    dots(app, ui, &mut state, dots_rect, width);
    if state
        .pager
        .step(ctx.input(|input| input.stable_dt).min(0.1))
    {
        ctx.request_repaint();
    }

    // The devices list is on show while its pane is: coming to the pane
    // reads the list, and leaving it closes the list, as closing the popup
    // does. A song waiting for a device waits while the pane is there.
    if let Some(i) = devices {
        let left = state.pager.pane();
        let seen = (left..left + state.slots).contains(&i);
        if seen && !app.show_devices {
            app.show_devices = true;
            if !state.devices_seen {
                app.devices_list_opened();
            }
        } else if !seen && state.devices_seen && app.show_devices {
            app.show_devices = false;
        }
        state.devices_seen = seen;
    }
    state.devices_flag = app.show_devices;

    // A pane swiped out of view is no longer the one the user is on.
    let left = state.pager.pane();
    if !state.order[left..left + state.slots].contains(&state.place) {
        state.place = state.order[left];
    }
    let position = state.pager.position(width);
    for (i, &pane) in state.order.iter().enumerate() {
        let x = (i as f32 - position) * width;
        if x <= -width || x >= width * state.slots as f32 {
            continue;
        }
        let rect = Rect::from_min_size(panes.min + vec2(x, 0.0), vec2(width, panes.height()));
        // A press in a pane makes it the one the user is on.
        if ctx.input(|input| {
            input.pointer.any_pressed()
                && input
                    .pointer
                    .press_origin()
                    .is_some_and(|origin| rect.intersect(panes).contains(origin))
        }) {
            state.place = pane;
        }
        let mut child = ui.new_child(
            UiBuilder::new()
                .id_salt(("phone-pane", pane.key()))
                .max_rect(rect),
        );
        child.shrink_clip_rect(panes);
        ctx.data_mut(|data| data.insert_temp(Id::new(PANE_WIDTH), rect.width()));
        draw(app, &mut child, pane);
        ctx.data_mut(|data| data.remove_temp::<f32>(Id::new(PANE_WIDTH)));
    }
    // A line between two panes side by side, where they meet when still.
    if state.slots == 2 {
        ui.painter_at(panes).vline(
            panes.left() + width,
            panes.y_range(),
            egui::Stroke::new(1.0, app.palette.outline),
        );
    }
    ui.advance_cursor_after_rect(region);

    // The panels' flags follow the pane, the way their buttons set them.
    let left = state.pager.pane();
    let wanted = Flags::showing(&state.order[left..left + state.slots]);
    let mut flipped = Flags::default();
    for pane in flips(now, wanted) {
        app.actions.push(match pane {
            Pane::Queue => Action::ToggleQueuePanel,
            Pane::Lyrics => Action::ToggleLyricsPanel,
            _ => Action::ToggleFriendsPanel,
        });
        match pane {
            Pane::Queue => flipped.queue = true,
            Pane::Lyrics => flipped.lyrics = true,
            _ => flipped.friends = true,
        }
    }
    state.seen = now;
    state.flipped = flipped;
    state.drawn = ctx.cumulative_pass_nr();
    ctx.data_mut(|data| data.insert_temp(id, state));
}

/// The top bar, for the pane the user is on: on pane 2 its search, Home
/// and Settings open there, and Back and Forward go through that pane's
/// pages.
pub(crate) fn top_bar(app: &mut App, ui: &mut Ui) {
    let on_pane_2 = ui
        .ctx()
        .data(|data| data.get_temp::<State>(Id::new(STATE)))
        .is_some_and(|state| state.place == Pane::Library);
    if !on_pane_2 {
        crate::ui::topbar::panel(app, ui);
    } else if app
        .with_library_page(|app| crate::ui::topbar::panel(app, ui))
        .is_none()
    {
        let before = app.actions.len();
        crate::ui::topbar::panel(app, ui);
        app.open_in_menu_2(before);
    }
}

fn draw(app: &mut App, ui: &mut Ui, pane: Pane) {
    match pane {
        // Pane 2 showing the Library: what it opens opens in it.
        Pane::Library => {
            let before = app.actions.len();
            crate::ui::sidebar::show(app, ui);
            app.open_in_menu_2(before);
        }
        Pane::Page => crate::ui::central(app, ui),
        Pane::Queue => crate::ui::queue::side_panel(app, ui),
        Pane::Lyrics => crate::ui::lyrics::side_panel(app, ui),
        Pane::Friends => crate::ui::friends::side_panel(app, ui),
        // The same inset as the activity pane's, so nothing meets the edge.
        Pane::Devices => {
            egui::Frame::new()
                .inner_margin(egui::Margin::symmetric(12, 12))
                .show(ui, |ui| {
                    let height = (ui.available_height() - 140.0).max(52.0);
                    crate::ui::devices::list(app, ui, height);
                });
        }
    }
}

impl Pane {
    fn icon(self) -> crate::theme::Icon {
        use crate::theme::Icon;
        match self {
            Pane::Friends => Icon::Users,
            Pane::Devices => Icon::Speaker,
            Pane::Page => Icon::House,
            Pane::Library => Icon::Library,
            Pane::Lyrics => Icon::Mic,
            Pane::Queue => Icon::ListVideo,
        }
    }
}

/// While a pane is drawn, its width: its panel fills it, and nothing it
/// draws there is a width the person chose.
pub(crate) fn pane_width(ctx: &Context) -> Option<f32> {
    if !enabled() {
        return None;
    }
    ctx.data(|data| data.get_temp::<f32>(Id::new(PANE_WIDTH)))
}

/// Something open over the panes, which Back closes before anything else.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Overlay {
    /// A menu or other popup.
    Popup,
    Dialog,
    Picker,
    Devices,
    NowPlaying,
    FullScreenLyrics,
}

/// What Back closes first, of what is open: the one drawn on top.
fn overlay_on_top(
    popup: bool,
    dialog: bool,
    picker: bool,
    devices: bool,
    now_playing: bool,
    lyrics: bool,
) -> Option<Overlay> {
    [
        (popup, Overlay::Popup),
        (dialog, Overlay::Dialog),
        (picker, Overlay::Picker),
        (devices, Overlay::Devices),
        (now_playing, Overlay::NowPlaying),
        (lyrics, Overlay::FullScreenLyrics),
    ]
    .into_iter()
    .find_map(|(open, overlay)| open.then_some(overlay))
}

fn overlay(app: &App, ctx: &Context) -> Option<Overlay> {
    overlay_on_top(
        egui::Popup::is_any_open(ctx),
        app.dialog.is_some(),
        app.picker.is_some(),
        app.show_devices && !app.devices_in_pane,
        app.now_playing_sheet,
        app.lyrics_fullscreen.is_some(),
    )
}

/// Before anything is drawn: Back closes what is open over the panes, and
/// the activity hears whether something is.
pub(crate) fn close_overlay(app: &mut App, ctx: &Context) {
    if enabled() {
        close_overlay_now(app, ctx);
    }
}

fn close_overlay_now(app: &mut App, ctx: &Context) {
    let open = overlay(app, ctx);
    // Read before `data_mut`: the context is locked inside it.
    let pass = ctx.cumulative_pass_nr();
    ctx.data_mut(|data| data.insert_temp(Id::new(OVERLAY), (pass, open.is_some())));
    let Some(open) = open else {
        return;
    };
    if !ctx.input_mut(|input| input.consume_key(Modifiers::NONE, Key::BrowserBack)) {
        return;
    }
    match open {
        Overlay::Popup => egui::Popup::close_all(ctx),
        Overlay::Dialog => app.actions.push(Action::CloseDialog),
        Overlay::Picker => app.actions.push(Action::ClosePicker),
        Overlay::Devices => app.show_devices = false,
        Overlay::NowPlaying => app.now_playing_sheet = false,
        Overlay::FullScreenLyrics => app.actions.push(Action::SetLyricsFullscreen(false)),
    }
    // The next frame tells the activity whether anything is left open.
    ctx.request_repaint();
}

/// Whether Back should come to the app rather than the system this frame:
/// something is open over the panes, or the panes are on screen and Back
/// has somewhere to go in them.
pub fn back_stays_in_app(ctx: &Context) -> bool {
    let pass = ctx.cumulative_pass_nr();
    let covered = ctx
        .data(|data| data.get_temp::<(u64, bool)>(Id::new(OVERLAY)))
        .is_some_and(|(seen, open)| seen == pass && open);
    covered
        || ctx
            .data(|data| data.get_temp::<State>(Id::new(STATE)))
            .is_some_and(|state| {
                state.drawn == ctx.cumulative_pass_nr()
                    && back_step(
                        state.place == Pane::Page,
                        state.picking,
                        state.history,
                        state.held,
                    )
                    .is_some()
            })
}

/// A sideways drag that started on the panes, off anything that keeps its
/// sideways drags, moves the panes. Up to `DECIDE_DISTANCE` it is nobody's
/// in particular; once it goes sideways the panes take it from whatever had
/// it, such as a list scrolling or a song row about to be carried.
fn edge_swipe(ctx: &Context, state: &mut State, panes: Rect, width: f32) {
    let id = Id::new(EDGE);
    // Last pass's: this pass's panes are drawn after this.
    let kept = ctx.data_mut(|data| {
        std::mem::take(data.get_temp_mut_or_default::<Vec<Rect>>(Id::new(KEEPS_SIDEWAYS)))
    });
    if ctx.is_being_dragged(id) && touch_cancelled(ctx) {
        // Android took the finger for its own gesture (Back, Home).
        ctx.stop_dragging();
        state.pager.release(0.0, width);
        return;
    }
    if ctx.is_being_dragged(id) {
        state
            .pager
            .drag(ctx.input(|input| input.pointer.delta().x), width);
        return;
    }
    if ctx.drag_stopped_id() == Some(id) {
        state
            .pager
            .release(ctx.input(|input| input.pointer.velocity().x), width);
        return;
    }
    let (down, origin, latest) = ctx.input(|input| {
        (
            input.pointer.primary_down(),
            input.pointer.press_origin(),
            input.pointer.latest_pos(),
        )
    });
    if !down {
        state.edge_left = false;
        return;
    }
    let (Some(origin), Some(latest), false) = (origin, latest, state.edge_left) else {
        return;
    };
    match edge_touch(panes, &kept, origin, latest - origin) {
        EdgeTouch::Wait => {}
        EdgeTouch::Leave => state.edge_left = true,
        EdgeTouch::Swipe => {
            ctx.set_dragged_id(id);
            // A song or playlist picked up to be carried is put down.
            egui::DragAndDrop::clear_payload(ctx);
            state.pager.drag(latest.x - origin.x, width);
        }
    }
}

/// Whether the finger went away without lifting: Android cancels a touch
/// it takes for a system gesture, and egui-winit then sends only
/// `PointerGone`, no release, so egui would go on counting the drag. On a
/// lift egui ends the drag in the same pass, so a drag with no pointer left
/// is a cancelled one.
fn touch_cancelled(ctx: &Context) -> bool {
    ctx.input(|input| input.pointer.latest_pos().is_none() && !input.pointer.any_released())
}

/// The icon of the device the music plays on, when that is another device
/// than this phone: the devices pane's icon in the row shows it.
fn playing_elsewhere(app: &App) -> Option<crate::theme::Icon> {
    elsewhere_icon(app.now_playing_shown().as_ref(), app.targets_own_soloist())
}

/// The icon of the device playing `now`, unless that is this phone (or its
/// own player, `own`).
fn elsewhere_icon(now: Option<&crate::app::NowPlaying>, own: bool) -> Option<crate::theme::Icon> {
    let now = now?;
    (!now.local && !own).then(|| {
        now.device_kind
            .as_deref()
            .map_or(crate::theme::Icon::Speaker, crate::ui::devices::device_icon)
    })
}

/// The row of pane icons, the one on screen in the accent colour with a
/// bar under it. A tap goes to the nearest icon's pane; a drag along the
/// row moves the panes.
fn dots(app: &App, ui: &mut Ui, state: &mut State, rect: Rect, width: f32) {
    let response = ui.interact(rect, Id::new("phone-pane-dots"), Sense::click_and_drag());
    if response.dragged() && touch_cancelled(ui.ctx()) {
        ui.ctx().stop_dragging();
        state.pager.release(0.0, width);
    } else if response.dragged() {
        state.pager.drag(response.drag_delta().x, width);
    }
    if response.drag_stopped() {
        let velocity = ui.input(|input| input.pointer.velocity().x);
        state.pager.release(velocity, width);
    }
    if response.clicked()
        && let Some(pos) = response.interact_pointer_pos()
    {
        let i = nearest_dot(rect.center().x, pos.x, state.order.len());
        bring(state, i, width);
    }
    let palette = app.palette;
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 0.0, palette.panel);
    let y = rect.center().y;
    let on = state.pager.pane()..state.pager.pane() + state.slots;
    let count = state.order.len();
    let elsewhere = playing_elsewhere(app);
    for (i, pane) in state.order.iter().enumerate() {
        let center = pos2(dot_x(rect.center().x, i as f32, count), y);
        let color = if on.contains(&i) {
            palette.accent
        } else {
            palette.dim
        };
        let icon = match (pane, elsewhere) {
            (Pane::Devices, Some(device)) => device,
            _ => pane.icon(),
        };
        icon.image(color, ICON_SIZE)
            .paint_at(ui, Rect::from_center_size(center, Vec2::splat(ICON_SIZE)));
        if *pane == Pane::Devices && elsewhere.is_some() {
            // Playing on another device: a lit mark beside its icon, as
            // the computer's device tile shows pressed in.
            painter.circle_filled(
                center + vec2(ICON_SIZE / 2.0 + 2.0, -ICON_SIZE / 2.0 + 2.0),
                3.0,
                palette.accent,
            );
        }
    }
    // A bar under the open panes' icons follows the panes as they move.
    let spread = (state.slots - 1) as f32;
    let at = state
        .pager
        .position(width)
        .clamp(0.0, count as f32 - 1.0 - spread);
    let x = dot_x(rect.center().x, at + spread / 2.0, count);
    painter.rect_filled(
        Rect::from_center_size(
            pos2(x, rect.bottom() - 5.0),
            vec2(ICON_SIZE + spread * DOT_SPACING, 2.5),
        ),
        1.0,
        palette.accent,
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    const NONE: Flags = Flags {
        queue: false,
        lyrics: false,
        friends: false,
    };

    #[test]
    fn back_goes_to_the_page_then_through_its_history_then_out() {
        // Away from the page, history or not, Back goes to the page.
        assert_eq!(back_step(false, false, true, None), Some(BackStep::Pane));
        assert_eq!(back_step(false, false, false, None), Some(BackStep::Pane));
        // On the page it goes back a page while there is one.
        assert_eq!(back_step(true, false, true, None), Some(BackStep::Page));
        // On the first page it leaves the app.
        assert_eq!(back_step(true, false, false, None), None);
    }

    /// The devices icon shows the device the music plays on, only when that
    /// is another one.
    #[test]
    fn the_devices_icon_shows_the_device_playing_elsewhere() {
        use crate::theme::Icon;
        let mut now = crate::app::NowPlaying {
            local: false,
            device_name: Some("Kitchen".into()),
            device_kind: Some("Smartphone".into()),
            uri: "spotify:track:x".into(),
            id: None,
            title: String::new(),
            artists: Vec::new(),
            subtitle: String::new(),
            album_name: String::new(),
            album_id: None,
            show_id: None,
            art_url: None,
            art_small: None,
            duration_ms: 1000,
            position_ms: 0,
            playing: true,
            loading: false,
            shuffle: false,
            repeat: crate::player::RepeatMode::Off,
            volume_percent: 50,
            can_control: true,
            can_set_volume: true,
            is_episode: false,
            resuming: false,
        };
        assert_eq!(elsewhere_icon(Some(&now), false), Some(Icon::Smartphone));
        assert_eq!(elsewhere_icon(Some(&now), true), None, "its own player");
        now.device_kind = None;
        assert_eq!(elsewhere_icon(Some(&now), false), Some(Icon::Speaker));
        now.local = true;
        assert_eq!(elsewhere_icon(Some(&now), false), None, "this phone");
        assert_eq!(elsewhere_icon(None, false), None, "nothing playing");
    }

    fn test_app() -> App {
        let root = std::env::temp_dir().join(format!(
            "spotifast-panes-test-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .expect("clock")
                .as_nanos()
        ));
        let mut app = App::new(
            &crate::backend::Waker::default(),
            crate::paths::AppDirs {
                config: root.join("config"),
                state: root.join("state"),
                cache: root.join("cache"),
            },
            crate::settings::Settings::default(),
            crate::app::AppOptions {
                media_controls: false,
                restore_sign_in: false,
                tray: false,
                autostart: false,
            },
        );
        // One pane at a time unless a test asks for two.
        app.settings.phone_two_panes = false;
        app
    }

    fn back_pressed() -> egui::RawInput {
        egui::RawInput {
            events: vec![egui::Event::Key {
                key: Key::BrowserBack,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: Modifiers::NONE,
            }],
            ..Default::default()
        }
    }

    #[test]
    fn back_with_a_dialog_open_closes_it_and_stays_in_the_app() {
        let mut app = test_app();
        app.dialog = Some(crate::model::Dialog::Shortcuts);
        let ctx = Context::default();
        let mut kept = false;
        let mut left = true;
        let mut output = ctx.run_ui(back_pressed(), |ui| {
            close_overlay_now(&mut app, ui.ctx());
            kept = back_stays_in_app(ui.ctx());
            left = ui.input(|input| input.key_pressed(Key::BrowserBack));
        });
        output.textures_delta.clear();
        assert!(kept, "Back stays the app's while the dialog is open");
        assert!(!left, "the press is used up closing the dialog");
        assert!(
            app.actions
                .iter()
                .any(|action| matches!(action, Action::CloseDialog))
        );
    }

    #[test]
    fn back_with_nothing_open_is_left_for_the_panes() {
        let mut app = test_app();
        let ctx = Context::default();
        let mut kept = true;
        let mut left = false;
        let mut output = ctx.run_ui(back_pressed(), |ui| {
            close_overlay_now(&mut app, ui.ctx());
            kept = back_stays_in_app(ui.ctx());
            left = ui.input(|input| input.key_pressed(Key::BrowserBack));
        });
        output.textures_delta.clear();
        assert!(!kept);
        assert!(left);
        assert!(app.actions.is_empty());
    }

    #[test]
    fn back_closes_what_is_on_top_first() {
        assert_eq!(overlay_on_top(false, false, false, false, false, false), None);
        // A menu opened over a dialog, over the Now Playing sheet, goes
        // first; then the dialog; and so on down.
        assert_eq!(
            overlay_on_top(true, true, true, true, true, true),
            Some(Overlay::Popup)
        );
        assert_eq!(
            overlay_on_top(false, true, true, true, true, true),
            Some(Overlay::Dialog)
        );
        assert_eq!(
            overlay_on_top(false, false, true, true, true, true),
            Some(Overlay::Picker)
        );
        assert_eq!(
            overlay_on_top(false, false, false, true, true, true),
            Some(Overlay::Devices)
        );
        assert_eq!(
            overlay_on_top(false, false, false, false, true, true),
            Some(Overlay::NowPlaying)
        );
        assert_eq!(
            overlay_on_top(false, false, false, false, false, true),
            Some(Overlay::FullScreenLyrics)
        );
    }

    #[test]
    fn back_unpicks_rows_on_the_page_before_going_back() {
        assert_eq!(back_step(true, true, true, None), Some(BackStep::Unpick));
        // Even on the first page, picked rows keep Back in the app.
        assert_eq!(back_step(true, true, false, None), Some(BackStep::Unpick));
        // Another pane goes to the page first, where the rows still show.
        assert_eq!(back_step(false, true, true, None), Some(BackStep::Pane));
    }

    #[test]
    fn back_in_the_library_pane_goes_through_its_page_then_shows_the_library() {
        // A page there with one before it goes back in that pane.
        assert_eq!(
            back_step(false, false, false, Some(true)),
            Some(BackStep::LibraryPage)
        );
        // At its first page it shows the Library again, even with the middle
        // page's history or picked rows waiting.
        assert_eq!(
            back_step(false, true, true, Some(false)),
            Some(BackStep::LeaveLibraryPage)
        );
        // With the Library showing there, Back goes to the page as before.
        assert_eq!(back_step(false, false, true, None), Some(BackStep::Pane));
    }

    #[test]
    fn a_panel_opened_elsewhere_brings_its_pane() {
        let now = Flags::showing(&[Pane::Lyrics]);
        assert_eq!(
            wanted_pane(NONE, NONE, now, &[Pane::Page]),
            Some(Pane::Lyrics)
        );
    }

    #[test]
    fn a_panel_this_layout_opened_brings_nothing() {
        let now = Flags::showing(&[Pane::Queue]);
        let flipped = Flags::showing(&[Pane::Queue]);
        assert_eq!(wanted_pane(NONE, flipped, now, &[Pane::Queue]), None);
    }

    #[test]
    fn closing_the_panel_on_screen_goes_to_the_page() {
        let seen = Flags::showing(&[Pane::Friends]);
        assert_eq!(
            wanted_pane(seen, NONE, NONE, &[Pane::Friends]),
            Some(Pane::Page)
        );
        // Closed while another pane is on screen: nowhere to go.
        assert_eq!(wanted_pane(seen, NONE, NONE, &[Pane::Library]), None);
    }

    #[test]
    fn opening_another_panel_wins_over_the_close_it_causes() {
        // The queue's button on the lyrics pane: opening the queue closed
        // the lyrics.
        let seen = Flags::showing(&[Pane::Lyrics]);
        let now = Flags::showing(&[Pane::Queue]);
        assert_eq!(
            wanted_pane(seen, NONE, now, &[Pane::Lyrics]),
            Some(Pane::Queue)
        );
    }

    #[test]
    fn flips_close_before_they_open() {
        let now = Flags::showing(&[Pane::Queue]);
        let wanted = Flags::showing(&[Pane::Lyrics]);
        assert_eq!(flips(now, wanted), vec![Pane::Queue, Pane::Lyrics]);
        let stacked = Flags {
            queue: true,
            lyrics: true,
            friends: false,
        };
        assert_eq!(
            flips(stacked, Flags::showing(&[Pane::Friends])),
            vec![Pane::Queue, Pane::Lyrics, Pane::Friends]
        );
        assert!(flips(wanted, wanted).is_empty());
    }

    #[test]
    fn the_whole_pane_takes_sideways_drags_only() {
        let panes = Rect::from_min_size(pos2(0.0, 100.0), vec2(400.0, 600.0));
        let left = pos2(20.0, 300.0);
        let right = pos2(380.0, 300.0);
        let middle = pos2(200.0, 300.0);
        assert_eq!(edge_touch(panes, &[], left, vec2(4.0, 1.0)), EdgeTouch::Wait);
        assert_eq!(edge_touch(panes, &[], left, vec2(30.0, 5.0)), EdgeTouch::Swipe);
        assert_eq!(edge_touch(panes, &[], right, vec2(-30.0, 5.0)), EdgeTouch::Swipe);
        assert_eq!(edge_touch(panes, &[], left, vec2(5.0, 30.0)), EdgeTouch::Leave);
        // The middle too, and a short move is enough.
        assert_eq!(edge_touch(panes, &[], middle, vec2(-9.0, 2.0)), EdgeTouch::Swipe);
        assert_eq!(edge_touch(panes, &[], middle, vec2(3.0, 20.0)), EdgeTouch::Leave);
        // A shelf that scrolls sideways keeps its drags; beside it is free.
        let shelf = Rect::from_min_size(pos2(0.0, 280.0), vec2(400.0, 60.0));
        assert_eq!(edge_touch(panes, &[shelf], middle, vec2(60.0, 0.0)), EdgeTouch::Leave);
        assert_eq!(
            edge_touch(panes, &[shelf], pos2(200.0, 400.0), vec2(60.0, 0.0)),
            EdgeTouch::Swipe
        );
        // Above the panes (the top bar) is not theirs.
        assert_eq!(
            edge_touch(panes, &[], pos2(20.0, 50.0), vec2(60.0, 0.0)),
            EdgeTouch::Leave
        );
    }

    /// Runs `edge_swipe` for one pass with `events`.
    fn swipe_pass(ctx: &Context, state: &mut State, events: Vec<egui::Event>) {
        let panes = Rect::from_min_size(pos2(0.0, 100.0), vec2(400.0, 600.0));
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(400.0, 800.0))),
            events,
            ..Default::default()
        };
        let mut output = ctx.run_ui(input, |ui| edge_swipe(ui.ctx(), state, panes, 400.0));
        output.textures_delta.clear();
    }

    #[test]
    fn panes_settle_when_android_takes_the_finger() {
        let ctx = Context::default();
        let mut state = State {
            pager: Pager::new(PANES.len(), HOME),
            order: PANES.to_vec(),
            home: HOME,
            slots: 1,
            place: Pane::Page,
            seen: NONE,
            flipped: NONE,
            page: Page::Home,
            edge_left: false,
            drawn: 0,
            history: false,
            picking: false,
            held_page: None,
            held: None,
            devices_flag: false,
            devices_seen: false,
        };
        let pressed = |x: f32, pressed: bool| egui::Event::PointerButton {
            pos: pos2(x, 300.0),
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        };
        let moved = |x: f32| egui::Event::PointerMoved(pos2(x, 300.0));
        swipe_pass(&ctx, &mut state, vec![moved(10.0), pressed(10.0, true)]);
        swipe_pass(&ctx, &mut state, vec![moved(40.0)]);
        swipe_pass(&ctx, &mut state, vec![moved(80.0)]);
        assert!(ctx.is_being_dragged(Id::new(EDGE)));
        assert!(state.pager.position(400.0) < HOME as f32);
        // A system gesture cancels the touch: no release, the pointer goes.
        swipe_pass(&ctx, &mut state, vec![egui::Event::PointerGone]);
        assert!(!ctx.is_being_dragged(Id::new(EDGE)));
        for _ in 0..200 {
            swipe_pass(&ctx, &mut state, Vec::new());
            state.pager.step(1.0 / 60.0);
        }
        assert_eq!(state.pager.pane(), HOME);
        assert!(!state.pager.moving());
    }

    #[test]
    fn a_tap_goes_to_the_nearest_dot() {
        let center = 200.0;
        for count in 1..=PANES.len() {
            for i in 0..count {
                assert_eq!(
                    nearest_dot(center, dot_x(center, i as f32, count), count),
                    i
                );
            }
            assert_eq!(nearest_dot(center, 0.0, count), 0);
            assert_eq!(nearest_dot(center, 400.0, count), count - 1);
        }
        assert_eq!(PANES[HOME], Pane::Page);
    }

    fn keys(names: &[&str]) -> Vec<String> {
        names.iter().map(|name| name.to_string()).collect()
    }

    /// Settings keeps the shown panes by name, in order; pane 1 can't go.
    #[test]
    fn the_settings_order_and_hide_the_panes() {
        assert_eq!(order(&[]), PANES.to_vec());
        assert_eq!(
            order(&keys(&["queue", "menu1", "lyrics"])),
            [Pane::Queue, Pane::Page, Pane::Lyrics]
        );
        assert_eq!(
            order(&keys(&["lyrics", "nonsense", "lyrics"])),
            [Pane::Page, Pane::Lyrics],
            "pane 1 comes back, first"
        );
        assert_eq!(order(&keys(&["nonsense"])), PANES.to_vec());
        for pane in PANES {
            assert_eq!(Pane::from_key(pane.key()), Some(pane));
        }
        let shown = order(&keys(&["queue", "menu1"]));
        assert_eq!(place(&shown, Pane::Page), Some(1));
        assert_eq!(place(&shown, Pane::Devices), None);
    }

    /// A hidden pane's panel isn't offered elsewhere: its tap would do
    /// nothing, as the pane can't come.
    #[test]
    fn a_hidden_pane_is_not_offered() {
        use crate::settings::SidePanel;
        for panel in SidePanel::ALL {
            assert!(!hidden(&[], panel), "the default shows all");
        }
        let shown = keys(&["menu1", "lyrics"]);
        assert!(!hidden(&shown, SidePanel::Lyrics));
        assert!(hidden(&shown, SidePanel::Queue));
        assert!(hidden(&shown, SidePanel::Friends));
        assert!(hidden(&shown, SidePanel::Library), "pane 2");
        // Off a phone nothing is hidden.
        let mut app = test_app();
        app.settings.phone_panes = shown;
        assert_eq!(hides(&app, SidePanel::Queue), enabled());
    }

    /// A changed order keeps the pane on screen, and the layout follows it.
    #[test]
    fn a_new_order_keeps_the_pane_on_screen() {
        let mut app = test_app();
        let ctx = Context::default();
        crate::theme::install(&ctx);
        let pass = |app: &mut App| {
            let mut output = ctx.run_ui(egui::RawInput::default(), |ui| show(app, ui));
            output.textures_delta.clear();
        };
        pass(&mut app);
        app.settings.phone_panes = keys(&["lyrics", "queue", "menu1"]);
        pass(&mut app);
        let state = ctx
            .data(|data| data.get_temp::<State>(Id::new(STATE)))
            .expect("the panes kept their state");
        assert_eq!(state.order, [Pane::Lyrics, Pane::Queue, Pane::Page]);
        assert_eq!(state.home, 2);
        assert_eq!(state.order[state.pager.pane()], Pane::Page);
    }

    /// The order asked for, left to right, opening on pane 1; each pane its own
    /// icon in the row that took the dots' place.
    #[test]
    fn the_panes_run_in_her_order_and_open_on_pane_1() {
        assert_eq!(
            PANES,
            [
                Pane::Friends,
                Pane::Devices,
                Pane::Page,
                Pane::Library,
                Pane::Lyrics,
                Pane::Queue,
            ]
        );
        assert_eq!(PANES[HOME], Pane::Page);
        let mut icons: Vec<_> = PANES
            .iter()
            .map(|pane| format!("{:?}", pane.icon()))
            .collect();
        icons.sort();
        icons.dedup();
        assert_eq!(icons.len(), PANES.len(), "one icon a pane");
    }

    /// Runs the panes for one pass on a screen `width` points wide.
    fn panes_pass(ctx: &Context, app: &mut App, width: f32) -> State {
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(width, 800.0))),
            ..Default::default()
        };
        let mut output = ctx.run_ui(input, |ui| show(app, ui));
        output.textures_delta.clear();
        ctx.data(|data| data.get_temp::<State>(Id::new(STATE)))
            .expect("the panes kept their state")
    }

    #[test]
    fn two_panes_need_the_setting_and_the_room() {
        assert_eq!(slots(false, 900.0, 6), 1, "switched off");
        assert_eq!(slots(true, 400.0, 6), 1, "a phone held upright");
        assert_eq!(slots(true, 900.0, 6), 2);
        assert_eq!(slots(true, 900.0, 1), 1, "only pane 1 shown");
        assert_eq!(
            slots(true, 700.0, 6),
            1,
            "two would be narrower than a page"
        );
        assert!(crate::settings::Settings::default().phone_two_panes);
    }

    /// Unfolding shows the pane the user was on beside its neighbour;
    /// folding again goes back to that same pane.
    #[test]
    fn unfolding_and_folding_keep_the_pane_the_user_is_on() {
        let mut app = test_app();
        app.settings.phone_two_panes = true;
        let ctx = Context::default();
        crate::theme::install(&ctx);
        let state = panes_pass(&ctx, &mut app, 400.0);
        assert_eq!(
            (state.slots, state.order[state.pager.pane()]),
            (1, Pane::Page)
        );
        // On the queue, the last pane: two show the lyrics beside it.
        let mut state = state;
        let queue = place(&state.order, Pane::Queue).unwrap();
        bring(&mut state, queue, 400.0);
        ctx.data_mut(|data| data.insert_temp(Id::new(STATE), state));
        let state = panes_pass(&ctx, &mut app, 900.0);
        assert_eq!(state.slots, 2);
        assert_eq!(
            &state.order[state.pager.pane()..state.pager.pane() + 2],
            [Pane::Lyrics, Pane::Queue]
        );
        assert_eq!(state.place, Pane::Queue);
        let state = panes_pass(&ctx, &mut app, 400.0);
        assert_eq!(
            (state.slots, state.order[state.pager.pane()]),
            (1, Pane::Queue)
        );
    }

    /// With two on screen, asking for one already in view moves nothing.
    #[test]
    fn a_pane_in_view_is_not_moved_to() {
        let mut app = test_app();
        app.settings.phone_two_panes = true;
        let ctx = Context::default();
        crate::theme::install(&ctx);
        let mut state = panes_pass(&ctx, &mut app, 900.0);
        let left = state.pager.pane();
        assert_eq!(state.order[left], Pane::Page, "pane 1 on the left at start");
        bring(&mut state, left + 1, 450.0);
        assert_eq!(state.pager.pane(), left);
        assert!(!state.pager.moving());
        assert_eq!(state.place, state.order[left + 1]);
        let last = state.order.len() - 1;
        bring(&mut state, last, 450.0);
        assert_eq!(
            state.pager.pane(),
            last - 1,
            "the last pane shows at the right"
        );
    }

    /// Drawing Settings' rows leaves the setting as it was.
    #[test]
    fn the_settings_rows_change_nothing_untouched() {
        let mut app = test_app();
        let ctx = Context::default();
        crate::theme::install(&ctx);
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
            assert!(!order_editor(&mut app, ui), "drawing alone changes nothing");
        });
        output.textures_delta.clear();
        assert!(app.settings.phone_panes.is_empty());
    }

    /// What opens the devices list on a computer brings its pane on a
    /// phone, instead of a popup over the panes.
    #[test]
    fn opening_the_devices_list_brings_its_pane() {
        let mut app = test_app();
        app.show_devices = true;
        let ctx = Context::default();
        crate::theme::install(&ctx);
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| show(&mut app, ui));
        output.textures_delta.clear();
        assert!(app.show_devices, "the list is on show, in its pane");
        assert!(app.devices_in_pane, "so no popup on top of the panes");
        let state = ctx
            .data(|data| data.get_temp::<State>(Id::new(STATE)))
            .expect("the panes kept their state");
        assert_eq!(PANES[state.pager.pane()], Pane::Devices);
    }

    /// Coming to the Devices pane by its icon puts the list on show, so it
    /// reads itself as the popup does; leaving the pane closes it.
    #[test]
    fn the_devices_list_is_on_show_while_its_pane_is() {
        let mut app = test_app();
        let ctx = Context::default();
        crate::theme::install(&ctx);
        let pass = |app: &mut App| {
            let mut output = ctx.run_ui(egui::RawInput::default(), |ui| show(app, ui));
            output.textures_delta.clear();
        };
        pass(&mut app);
        assert!(!app.show_devices, "pane 1 first");
        let go = |pane: Pane| {
            let mut state = ctx
                .data(|data| data.get_temp::<State>(Id::new(STATE)))
                .unwrap();
            state.pager.go_to(place(&state.order, pane).unwrap(), 400.0);
            ctx.data_mut(|data| data.insert_temp(Id::new(STATE), state));
        };
        go(Pane::Devices);
        pass(&mut app);
        assert!(app.show_devices, "on show in its pane");
        // The app closing the list, as a chosen device does, while the pane
        // stays on screen: still on show.
        app.show_devices = false;
        pass(&mut app);
        assert!(app.show_devices);
        go(Pane::Page);
        pass(&mut app);
        assert!(!app.show_devices, "leaving the pane closes the list");
    }

    /// One pass of the panes with `input` on a screen `width` points wide,
    /// then what they asked for.
    fn pass_with(ctx: &Context, app: &mut App, width: f32, input: egui::RawInput) -> State {
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(width, 800.0))),
            ..input
        };
        let mut output = ctx.run_ui(input, |ui| show(app, ui));
        output.textures_delta.clear();
        app.apply_actions(ctx);
        ctx.data(|data| data.get_temp::<State>(Id::new(STATE)))
            .expect("the panes kept their state")
    }

    fn set_state(ctx: &Context, state: State) {
        ctx.data_mut(|data| data.insert_temp(Id::new(STATE), state));
    }

    fn phone_app() -> (App, Context) {
        let mut app = test_app();
        app.phone = true;
        app.settings.phone_two_panes = true;
        let ctx = Context::default();
        crate::theme::install(&ctx);
        (app, ctx)
    }

    /// Pane 2 holds any page pane 1 can, and what its page opens stays in
    /// it; the Library opened there is that pane holding no page.
    #[test]
    fn pane_2_holds_any_page_and_keeps_what_it_opens() {
        let (mut app, ctx) = phone_app();
        for page in [
            Page::Home,
            Page::Search,
            Page::Settings,
            Page::Queue,
            Page::Game,
        ] {
            assert!(app.library_pane_fits(&page), "{page:?}");
        }
        assert!(!app.library_pane_fits(&Page::Library));
        app.apply(Action::OpenInLibraryPane(Page::Settings), &ctx);
        assert_eq!(app.library_pane_page(), Some(&Page::Settings));
        assert_eq!(*app.middle_page(), Page::Home);
        app.with_library_page(|app| app.actions.push(Action::Open(Page::Search)));
        app.apply_actions(&ctx);
        assert_eq!(app.library_pane_page(), Some(&Page::Search));
        assert_eq!(*app.middle_page(), Page::Home, "pane 1 stays");
        app.with_library_page(|app| app.actions.push(Action::Back));
        app.apply_actions(&ctx);
        assert_eq!(app.library_pane_page(), Some(&Page::Settings));
        app.with_library_page(|app| app.actions.push(Action::Open(Page::Library)));
        app.apply_actions(&ctx);
        assert_eq!(app.library_pane_page(), None, "its Library again");
        assert_eq!(*app.middle_page(), Page::Home);
        // A computer's two panes are the same equals.
        app.phone = false;
        assert!(app.library_pane_fits(&Page::Home));
    }

    /// Each menu showing the Library opens what is tapped there in itself.
    #[test]
    fn each_menu_showing_the_library_opens_in_itself() {
        let (mut app, ctx) = phone_app();
        let one = Page::Playlist("one".into());
        let two = Page::Playlist("two".into());
        // Pane 2's Library; it has no pages to go back through.
        let before = app.actions.len();
        app.actions.push(Action::Open(one.clone()));
        app.actions.push(Action::Back);
        app.open_in_menu_2(before);
        assert!(matches!(
            &app.actions[before..],
            [Action::OpenInLibraryPane(page)] if *page == one
        ));
        app.apply_actions(&ctx);
        assert_eq!(app.library_pane_page(), Some(&one));
        assert_eq!(*app.middle_page(), Page::Home);
        // Pane 1's Library.
        app.apply(Action::Open(Page::Library), &ctx);
        assert_eq!(*app.middle_page(), Page::Library);
        let before = app.actions.len();
        app.actions.push(Action::Open(two.clone()));
        app.open_beside_the_middle(before);
        app.apply_actions(&ctx);
        assert_eq!(*app.middle_page(), two);
        assert_eq!(app.library_pane_page(), Some(&one), "pane 2 kept its page");
    }

    /// Two panels side by side stay open together, whatever the setting
    /// for stacking side panels says.
    #[test]
    fn two_panels_side_by_side_stay_open() {
        let (mut app, ctx) = phone_app();
        app.settings.stack_side_panels = false;
        let mut state = pass_with(&ctx, &mut app, 900.0, Default::default());
        let queue = place(&state.order, Pane::Queue).unwrap();
        bring(&mut state, queue, 450.0);
        set_state(&ctx, state);
        for _ in 0..4 {
            pass_with(&ctx, &mut app, 900.0, Default::default());
            assert!(app.show_lyrics_panel && app.show_queue_panel);
        }
        let state = pass_with(&ctx, &mut app, 900.0, Default::default());
        let left = state.pager.pane();
        assert_eq!(&state.order[left..left + 2], [Pane::Lyrics, Pane::Queue]);
        assert_eq!(state.place, Pane::Queue);
    }

    /// With both panes side by side, Back goes back in the one the user is
    /// on: pane 1's pages there, pane 2's held page there.
    #[test]
    fn back_follows_the_menu_the_user_is_on() {
        let (mut app, ctx) = phone_app();
        let one = Page::Playlist("one".into());
        let two = Page::Playlist("two".into());
        pass_with(&ctx, &mut app, 900.0, Default::default());
        app.apply(Action::Open(one.clone()), &ctx);
        app.apply(Action::OpenInLibraryPane(two.clone()), &ctx);
        let mut state = pass_with(&ctx, &mut app, 900.0, Default::default());
        let left = state.pager.pane();
        assert_eq!(&state.order[left..left + 2], [Pane::Page, Pane::Library]);
        assert_eq!(state.place, Pane::Library, "the page held brought pane 2");
        state.place = Pane::Page;
        set_state(&ctx, state);
        pass_with(&ctx, &mut app, 900.0, back_pressed());
        assert_eq!(*app.middle_page(), Page::Home, "pane 1 went back");
        assert_eq!(app.library_pane_page(), Some(&two), "pane 2 kept its page");
        let mut state = pass_with(&ctx, &mut app, 900.0, Default::default());
        state.place = Pane::Library;
        set_state(&ctx, state);
        pass_with(&ctx, &mut app, 900.0, Default::default());
        pass_with(&ctx, &mut app, 900.0, back_pressed());
        assert_eq!(app.library_pane_page(), None, "pane 2 shows its Library");
        assert_eq!(*app.middle_page(), Page::Home);
        let state = pass_with(&ctx, &mut app, 900.0, back_pressed());
        assert_eq!(state.place, Pane::Page, "then Back goes to pane 1");
    }

    /// A press in a pane makes it the one the user is on.
    #[test]
    fn a_press_picks_the_pane() {
        let (mut app, ctx) = phone_app();
        let state = pass_with(&ctx, &mut app, 900.0, Default::default());
        assert_eq!(state.place, Pane::Page);
        let at = pos2(675.0, 300.0);
        let press = egui::RawInput {
            events: vec![
                egui::Event::PointerMoved(at),
                egui::Event::PointerButton {
                    pos: at,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: Modifiers::NONE,
                },
            ],
            ..Default::default()
        };
        let state = pass_with(&ctx, &mut app, 900.0, press);
        assert_eq!(state.place, Pane::Library);
    }

    /// A panel closed elsewhere while it shows beside pane 1 goes out of
    /// view, so the panes don't open it again.
    #[test]
    fn a_panel_closed_beside_the_page_leaves_the_screen() {
        let (mut app, ctx) = phone_app();
        app.settings.phone_panes = keys(&["lyrics", "menu1", "queue"]);
        let mut state = pass_with(&ctx, &mut app, 900.0, Default::default());
        state.pager.jump(0);
        set_state(&ctx, state);
        pass_with(&ctx, &mut app, 900.0, Default::default());
        pass_with(&ctx, &mut app, 900.0, Default::default());
        assert!(app.show_lyrics_panel);
        app.show_lyrics_panel = false;
        let state = pass_with(&ctx, &mut app, 900.0, Default::default());
        let left = state.pager.pane();
        assert_eq!(&state.order[left..left + 2], [Pane::Page, Pane::Queue]);
        assert_eq!(state.place, Pane::Page);
        pass_with(&ctx, &mut app, 900.0, Default::default());
        assert!(!app.show_lyrics_panel, "and stays closed");
    }

    /// Hiding the pane the user is on goes back to pane 1.
    #[test]
    fn hiding_the_pane_the_user_is_on_goes_to_pane_1() {
        let (mut app, ctx) = phone_app();
        app.settings.phone_panes = keys(&["queue", "lyrics", "menu1"]);
        let mut state = pass_with(&ctx, &mut app, 400.0, Default::default());
        bring(&mut state, 0, 400.0);
        set_state(&ctx, state);
        let state = pass_with(&ctx, &mut app, 400.0, Default::default());
        assert_eq!(state.place, Pane::Queue);
        app.settings.phone_panes = keys(&["lyrics", "menu1"]);
        let state = pass_with(&ctx, &mut app, 400.0, Default::default());
        assert_eq!(state.place, Pane::Page);
        assert_eq!(state.order[state.pager.pane()], Pane::Page);
    }

    /// The top bar on pane 2 is that pane's: Search typed there opens in it,
    /// with or without a page held.
    #[test]
    fn the_top_bar_on_pane_2_opens_there() {
        let (mut app, ctx) = phone_app();
        let mut state = pass_with(&ctx, &mut app, 900.0, Default::default());
        state.place = Pane::Library;
        set_state(&ctx, state);
        for held in [false, true] {
            if held {
                app.apply(Action::OpenInLibraryPane(Page::Settings), &ctx);
            }
            let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
                top_bar(&mut app, ui);
                let before = app.actions.len();
                // What the search field asks for when typed in.
                if held {
                    app.with_library_page(|app| app.actions.push(Action::Open(Page::Search)));
                } else {
                    app.actions.push(Action::Open(Page::Search));
                    app.open_in_menu_2(before);
                }
            });
            output.textures_delta.clear();
            app.apply_actions(&ctx);
            assert_eq!(app.library_pane_page(), Some(&Page::Search), "held: {held}");
            assert_eq!(*app.middle_page(), Page::Home);
            app.apply(Action::LeaveLibraryPage, &ctx);
        }
    }

    #[test]
    fn a_stop_without_a_pane() {
        assert_eq!(stop_without(1, 0, 2, 2), Some(1));
        assert_eq!(stop_without(1, 2, 2, 2), Some(0));
        assert_eq!(stop_without(0, 1, 2, 2), None, "pane 1 first");
        assert_eq!(stop_without(3, 0, 1, 6), Some(3));
    }
}
