//! Navigation arrows, search, and the buttons after it, across the whole
//! window above the Library, the page and the side panels.

use std::sync::Arc;

use egui::{Align, CornerRadius, Galley, Layout, Sense, Vec2, pos2, vec2};

use crate::app::App;
use crate::i18n::{gettext, ngettext};
use crate::model::{Action, BackgroundActivity, Page};
use crate::theme::{self, Icon, Palette};

/// The gap the bar keeps between everything it lays out.
const ITEM_SPACING: f32 = 8.0;
/// The account avatar, and the icon in each of the three buttons beside it.
const AVATAR_SIZE: f32 = 36.0;
const ICON_BUTTON_ICON: f32 = 19.0;
/// `theme::icon_button` pads its icon by 12 px.
const ICON_BUTTON_SIZE: f32 = ICON_BUTTON_ICON + 12.0;
const SPINNER_SIZE: f32 = 15.0;
/// The request counter's bar, before its percentage.
const METER_BAR_WIDTH: f32 = 36.0;
/// A badge is as tall as its text plus this, and as wide as its text plus
/// the padding its own label needs.
const BADGE_PADDING_Y: f32 = 12.0;
const DEVICE_BADGE_PADDING: f32 = 28.0;
/// The text starts 24 px in; leave 8 px after it to match the space before
/// the icon.
const UPDATE_BADGE_PADDING: f32 = 32.0;
/// The width the search field aims for, the most it ever takes, and the
/// least it shrinks to before the badges give up their labels instead.
const SEARCH_IDEAL: f32 = 200.0;
const SEARCH_MAX: f32 = 440.0;
const SEARCH_FLOOR: f32 = 130.0;
// After the badges collapse, a right panel can leave less than 130 points.
// Keep the original 80-point minimum inside the page's own toolbar.
const SEARCH_MIN: f32 = 80.0;
/// Everything after the field whose width never changes: a page padding's
/// margin at the end, the avatar, the gap before it, the three icon
/// buttons, and the spacing between them. The spinner, the badges and the
/// tiles are measured on top of it because they come and go.
const RIGHT_CONTROLS_WIDTH: f32 =
    super::widgets::PAGE_PADDING + AVATAR_SIZE + 4.0 + 3.0 * ICON_BUTTON_SIZE + 3.0 * ITEM_SPACING;
/// The devices, lyrics, queue and listening activity tiles, in the order
/// they stay.
const PANE_TILES: usize = 4;
/// What one pane tile takes, with its gap, and the gap before the first.
const PANE_TILE_WIDTH: f32 = ICON_BUTTON_SIZE + ITEM_SPACING;
const PANE_TILES_GAP: f32 = 4.0;
/// The gap between the pane tiles and the sleep timer's moon, and what the
/// moon takes with it: the moon opens a menu, not a pane.
const SLEEP_GAP: f32 = 16.0;
const SLEEP_WIDTH: f32 = SLEEP_GAP + PANE_TILE_WIDTH;

/// How many pane tiles fit in `room` beside `controls` and the badges as
/// `icons`, keeping the field readable: they give way after the badges'
/// labels, Listening activity first, and what doesn't fit moves into the
/// account menu.
fn pane_tiles_fit(room: f32, controls: f32, icons: f32) -> usize {
    (1..=PANE_TILES)
        .rev()
        .find(|&count| room - controls - pane_tiles_width(count) - icons >= SEARCH_FLOOR)
        .unwrap_or(0)
}

fn pane_tiles_width(count: usize) -> f32 {
    if count == 0 {
        0.0
    } else {
        PANE_TILES_GAP + count as f32 * PANE_TILE_WIDTH
    }
}

/// What precedes the field until the bar has drawn once: the padding, the
/// back and forward buttons and the gaps after them.
const LEAD_GUESS: f32 = LEFT_PADDING + 2.0 * 32.0 + 3.0 * ITEM_SPACING + 8.0;
/// Before the back button, in the window's corner: the Library's own margin.
const LEFT_PADDING: f32 = 12.0;
/// A badge collapsed to its icon: a square as tall as its 12.5 pt label.
const BADGE_CHIP: f32 = 15.0 + BADGE_PADDING_Y;

fn lead_id() -> egui::Id {
    egui::Id::new("topbar-lead")
}

/// Between Forward and Undo: a little wider than between the buttons of a pair.
const UNDO_ARROWS_GAP: f32 = 14.0;
/// What the undo and redo arrows and Refresh everything (between Back and
/// Forward) take from the bar, with the gaps before them.
const UNDO_ARROWS_WIDTH: f32 = UNDO_ARROWS_GAP + 32.0 + ITEM_SPACING + 32.0 + ITEM_SPACING + 32.0;

fn undo_arrows_id() -> egui::Id {
    egui::Id::new("topbar-undo-arrows")
}

/// Whether the top bar showed the undo arrows this frame; where it didn't,
/// the Library's header shows them instead.
pub fn undo_arrows_shown(ctx: &egui::Context) -> bool {
    ctx.data(|data| data.get_temp(undo_arrows_id()))
        .unwrap_or(false)
}

/// The arrows show only where the bar keeps, beside them, all it would have
/// without them at its narrowest: every pane tile and a readable field.
fn undo_arrows_fit(width: f32, least: f32) -> bool {
    !cfg!(target_os = "android")
        && width
            >= least
                + UNDO_ARROWS_WIDTH
                + PANE_TILES_GAP
                + PANE_TILES as f32 * PANE_TILE_WIDTH
                + (SEARCH_FLOOR - SEARCH_MIN)
}

/// The narrowest the bar, and so the page under it, can be before its
/// controls run into each other: the narrowest field, with the spinner, the
/// sleep timer's moon and both badges as icons. Counting them even while they are away keeps the
/// panels and the window from changing width as they come and go.
pub fn least_width(ctx: &egui::Context) -> f32 {
    let lead = ctx
        .data(|data| data.get_temp(lead_id()))
        .unwrap_or(LEAD_GUESS);
    least_width_after(lead)
}

fn least_width_after(lead: f32) -> f32 {
    lead + SEARCH_MIN
        + RIGHT_CONTROLS_WIDTH
        + SLEEP_WIDTH
        + SPINNER_SIZE
        + ITEM_SPACING
        + 2.0 * (ITEM_SPACING + BADGE_CHIP)
}

/// How the top bar divides itself for one window width.
#[derive(Clone, Copy, Debug, PartialEq)]
struct TopbarFit {
    /// How wide the search field may be.
    search: f32,
    /// Whether the badges have the room to spell themselves out.
    labels: bool,
}

/// Divide the bar. The search field keeps the half it has always had, but
/// never so much that what follows it runs past the bar, and the badges
/// fall back to their icons before the field shrinks past reading size.
///
/// `labelled` and `icons` are what the badges ask for with and without their
/// text, each already including the spacing that precedes it.
fn topbar_fit(room: f32, controls: f32, labelled: f32, icons: f32) -> TopbarFit {
    // SEARCH_IDEAL is above SEARCH_FLOOR, so the clamp below is well ordered.
    let ideal = (room * 0.5).clamp(SEARCH_IDEAL, SEARCH_MAX);
    let labels = room - controls - labelled >= SEARCH_FLOOR;
    let badges = if labels { labelled } else { icons };
    TopbarFit {
        search: (room - controls - badges).clamp(SEARCH_MIN, ideal),
        labels,
    }
}

/// What a badge asks of the bar, including the spacing before it.
fn badge_width(galley: Option<&Arc<Galley>>, padding: f32, labels: bool) -> f32 {
    galley.map_or(0.0, |galley| {
        ITEM_SPACING
            + if labels {
                galley.size().x + padding
            } else {
                galley.size().y + BADGE_PADDING_Y
            }
    })
}

/// A pill after the buttons: an icon with its label, or the icon
/// alone once the bar is too narrow to spare the room for words.
fn badge(
    ui: &mut egui::Ui,
    palette: &Palette,
    icon: Icon,
    galley: Arc<Galley>,
    padding: f32,
    labels: bool,
) -> egui::Response {
    let height = galley.size().y + BADGE_PADDING_Y;
    let size = if labels {
        vec2(galley.size().x + padding, height)
    } else {
        Vec2::splat(height)
    };
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    // Collapsed to its icon the badge has no text on screen, so its label
    // reaches a screen reader as the widget's name.
    response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::WidgetType::Button, ui.is_enabled(), galley.text())
    });
    ui.painter().rect_filled(
        rect,
        CornerRadius::same(14),
        palette.accent.gamma_multiply(0.16),
    );
    let icon_center = if labels {
        pos2(rect.left() + 14.0, rect.center().y)
    } else {
        rect.center()
    };
    icon.image(palette.accent, 13.0).paint_at(
        ui,
        egui::Rect::from_center_size(icon_center, Vec2::splat(13.0)),
    );
    if labels {
        ui.painter().galley(
            pos2(rect.left() + 24.0, rect.center().y - galley.size().y / 2.0),
            galley,
            palette.accent,
        );
    }
    response
}

/// The buttons at the start of the bar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Nav {
    Back,
    RefreshAll,
    Forward,
    Undo,
    Redo,
}

/// The order of the buttons at the start of the bar, left to right: Back,
/// Refresh everything between it and Forward (round 177), then undo and
/// redo. Without `arrows`, in a narrow window or on a phone, Refresh and the
/// undo arrows give way and Back and Forward stand together.
fn nav_order(arrows: bool) -> &'static [Nav] {
    if arrows {
        &[Nav::Back, Nav::RefreshAll, Nav::Forward, Nav::Undo, Nav::Redo]
    } else {
        &[Nav::Back, Nav::Forward]
    }
}

fn nav_button(
    ui: &mut egui::Ui,
    palette: &Palette,
    icon: Icon,
    enabled: bool,
    tooltip: &str,
) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(
        Vec2::splat(32.0),
        if enabled {
            Sense::click()
        } else {
            Sense::hover()
        },
    );
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, enabled, tooltip));
    if ui.is_rect_visible(rect) {
        let fill = if palette.dark {
            egui::Color32::from_black_alpha(90)
        } else {
            egui::Color32::from_black_alpha(20)
        };
        ui.painter().circle_filled(rect.center(), 16.0, fill);
        let color = if !enabled {
            palette.dim
        } else if response.hovered() || response.has_focus() {
            palette.text
        } else {
            palette.secondary
        };
        theme::paint_icon(ui, icon, rect, 20.0, color);
    }
    theme::focus_ring(ui, &response);
    if enabled {
        response.on_hover_text(tooltip)
    } else {
        response
    }
}

/// The bar as the window's top panel, over the Library and the side panels
/// too: drawn before them, in the colour they share.
pub fn panel(app: &mut App, ui: &mut egui::Ui) {
    let window_controls = reservation(ui.ctx(), ui.available_width());
    let height =
        theme::top_bar_height() + theme::titlebar_inset(ui.ctx()) + window_controls.topbar_top;
    egui::Panel::top("top-bar")
        .exact_size(height)
        .resizable(false)
        .show_separator_line(false)
        .frame(egui::Frame::new().fill(app.palette.panel))
        .show(ui, |ui| show(app, ui));
}

/// The room the window's own controls take from the bar: beside its controls
/// on the right, above them where they don't fit or sit on the left.
fn reservation(ctx: &egui::Context, width: f32) -> super::WindowControlsReservation {
    let mut controls = super::window_controls_reservation(ctx, width);
    controls.topbar_top = controls
        .topbar_top
        .max(super::linux_left_controls_inset(ctx));
    controls
}

pub fn show(app: &mut App, ui: &mut egui::Ui) {
    let palette = app.palette;
    let locale = app.locale;
    let width = ui.available_width();
    let window_controls = reservation(ui.ctx(), width);
    // Where the titlebar used to be: the bar grows upwards into that space and
    // its empty parts drag the window.
    let inset = theme::titlebar_inset(ui.ctx());
    let content_height = theme::top_bar_height() + inset;
    if fastframe_titlebar::enabled() {
        fastframe_titlebar::drag(
            ui,
            egui::Rect::from_min_size(
                ui.cursor().min,
                vec2(width, content_height + window_controls.topbar_top),
            ),
        );
    }
    // Balance the visible Windows header, including the gap below the
    // control row.
    let top_padding = if cfg!(windows) && fastframe_titlebar::enabled() {
        4.0
    } else {
        0.0
    };
    ui.add_space(window_controls.topbar_top + top_padding);
    ui.allocate_ui_with_layout(
        vec2(width, content_height - top_padding),
        Layout::left_to_right(Align::Center),
        |ui| {
            ui.add_space(LEFT_PADDING);
            ui.spacing_mut().item_spacing.x = ITEM_SPACING;
            // Back, Refresh everything, Forward; then undo and redo. Refresh
            // and the undo arrows give way first where the window is narrow
            // (the Library's header then holds undo and redo), so the bar's
            // narrowest width stays what it was.
            let arrows = undo_arrows_fit(width, least_width(ui.ctx()));
            ui.ctx()
                .data_mut(|data| data.insert_temp(undo_arrows_id(), arrows));
            for nav in nav_order(arrows) {
                match nav {
                    Nav::Back => {
                        let enabled = app.can_go_back();
                        let response = nav_button(
                            ui,
                            &palette,
                            Icon::ChevronLeft,
                            enabled,
                            &gettext(locale, "Back"),
                        );
                        if !enabled {
                            response.on_hover_text(gettext(locale, "Nothing to go back to"));
                        } else if response.clicked() {
                            app.actions.push(Action::Back);
                        }
                    }
                    Nav::Forward => {
                        let enabled = app.can_go_forward();
                        let response = nav_button(
                            ui,
                            &palette,
                            Icon::ChevronRight,
                            enabled,
                            &gettext(locale, "Forward"),
                        );
                        if !enabled {
                            response.on_hover_text(gettext(locale, "Nothing to go forward to"));
                        } else if response.clicked() {
                            app.actions.push(Action::Forward);
                        }
                    }
                    Nav::RefreshAll => {
                        let everything = super::keys::platform_shortcut(
                            // Translators: Top bar button: reads the Library, every open pane, the queue and the devices from Spotify again.
                            &gettext(locale, "Refresh everything (Ctrl+F5)"),
                            // Translators: Top bar button: reads the Library, every open pane, the queue and the devices from Spotify again.
                            &gettext(locale, "Refresh everything (Cmd+F5)"),
                        )
                        .to_owned();
                        if nav_button(ui, &palette, Icon::Refresh, true, &everything).clicked() {
                            app.actions.push(Action::RefreshAll);
                        }
                    }
                    Nav::Undo => {
                        ui.add_space(UNDO_ARROWS_GAP - ITEM_SPACING);
                        let undo = super::keys::platform_shortcut(
                            &gettext(locale, "Undo (Ctrl+Z)"),
                            &gettext(locale, "Undo (Cmd+Z)"),
                        )
                        .to_owned();
                        if nav_button(ui, &palette, Icon::Undo, app.can_undo(), &undo).clicked() {
                            app.actions.push(Action::Undo);
                        }
                    }
                    Nav::Redo => {
                        let redo = super::keys::platform_shortcut(
                            &gettext(locale, "Redo (Ctrl+Y)"),
                            &gettext(locale, "Redo (Cmd+Shift+Z)"),
                        )
                        .to_owned();
                        if nav_button(ui, &palette, Icon::Redo, app.can_redo(), &redo).clicked() {
                            app.actions.push(Action::Redo);
                        }
                    }
                }
            }
            // A phone's Library is a pane of its own, never hidden.
            if !cfg!(target_os = "android")
                && !app.settings.sidebar_visible
                && nav_button(
                    ui,
                    &palette,
                    Icon::PanelLeft,
                    true,
                    super::keys::platform_shortcut(
                        &gettext(locale, "Show pane 2 (Ctrl+B)"),
                        &gettext(locale, "Show pane 2 (Cmd+B)"),
                    ),
                )
                .clicked()
            {
                app.actions.push(Action::ToggleSidebar);
            }
            ui.add_space(8.0);

            // The badges follow the buttons but grow with their text, so
            // measure them here, before the search field takes its share.
            let remote_now = app
                .now_playing()
                .filter(|now| !now.local && !app.targets_own_soloist());
            let device_icon = remote_now
                .as_ref()
                .and_then(|now| now.device_kind.as_deref())
                .map_or(Icon::Speaker, crate::ui::devices::device_icon);
            let device_galley = remote_now.map(|now| {
                let label = match now.device_name {
                    Some(device) => {
                        // Translators: {device} is the name of the device playing the music.
                        gettext(locale, "Playing on {device}").replace("{device}", &device)
                    }
                    None => gettext(locale, "Playing on another device").into_owned(),
                };
                ui.painter()
                    .layout_no_wrap(label, theme::medium(12.5), palette.accent)
            });
            let update = app.update.clone();
            let update_galley = update.as_ref().map(|update| {
                let label = match &app.update_download {
                    crate::updates::DownloadState::Ready(_) => {
                        gettext(locale, "Update ready").into_owned()
                    }
                    crate::updates::DownloadState::Downloading { .. } => {
                        gettext(locale, "Downloading update…").into_owned()
                    }
                    _ => {
                        // Translators: {version} is a version number such as 1.2.0.
                        gettext(locale, "Update to {version}").replace("{version}", &update.version)
                    }
                };
                ui.painter()
                    .layout_no_wrap(label, theme::medium(12.5), palette.accent)
            });
            // The borderless window has no title, so the versions can sit in
            // the bar instead, beside the update badge.
            let version_galley = (app.settings.show_version
                && app.settings.custom_titlebar
                && (cfg!(target_os = "linux") || app.windows_controls_visible()))
            .then(|| {
                ui.painter().layout_no_wrap(
                    crate::app::FORK_VERSION.to_owned(),
                    theme::regular(12.0),
                    palette.dim,
                )
            });
            // The request counter sits beside the versions and gives way
            // with them.
            let meter = (app.settings.request_counter != crate::settings::RequestCounter::Off)
                .then(|| app.backend.activity().request_meter());
            let meter_bar = app.settings.request_counter == crate::settings::RequestCounter::Bar
                && meter.is_some_and(|(_, limit)| limit.is_some());
            let meter_galley = meter.map(|(sent, limit)| {
                let text = match limit {
                    // Translators: The request counter in the top bar, such as 37%.
                    Some(limit) => gettext(locale, "{percent}%").replace(
                        "{percent}",
                        &(u64::from(sent) * 100 / u64::from(limit)).to_string(),
                    ),
                    None => ngettext(
                        locale,
                        // Translators: The request counter in the top bar before Spotify has refused a request, so it has no 100%.
                        "{count} request",
                        "{count} requests",
                        sent,
                    )
                    .replace("{count}", &sent.to_string()),
                };
                ui.painter()
                    .layout_no_wrap(text, theme::regular(12.0), palette.dim)
            });
            let meter_width = meter_galley.as_ref().map_or(0.0, |galley| {
                galley.size().x
                    + ITEM_SPACING
                    + if meter_bar { METER_BAR_WIDTH + 6.0 } else { 0.0 }
            });
            // Ask once, so the bar reserves room for exactly the spinner it
            // then draws.
            let activity = app.background_activity();
            let busy = activity.is_some();
            let badges = |labels: bool, version: bool| {
                badge_width(device_galley.as_ref(), DEVICE_BADGE_PADDING, labels)
                    + badge_width(update_galley.as_ref(), UPDATE_BADGE_PADDING, labels)
                    + match &version_galley {
                        Some(galley) if version => galley.size().x + ITEM_SPACING,
                        _ => 0.0,
                    }
                    + if version { meter_width } else { 0.0 }
            };
            let controls = RIGHT_CONTROLS_WIDTH
                - if !app.visualizers_available() {
                    ICON_BUTTON_SIZE + ITEM_SPACING
                } else {
                    0.0
                }
                + if !app.network_reachable {
                    ICON_BUTTON_SIZE + 4.0
                } else {
                    0.0
                }
                + if busy {
                    SPINNER_SIZE + ITEM_SPACING
                } else {
                    0.0
                };

            // A computer's sleep timer stands under the player bar's mute
            // tile; when the bar, drawn first, didn't show it, as with that
            // tile hidden, it is here after the pane tiles. A narrow
            // window's stays in its stacked bar.
            let moon = !super::player_bar::stacked(width)
                && !super::player_bar::moon_drawn(ui.ctx());
            let controls = controls + if moon { SLEEP_WIDTH } else { 0.0 };
            let search_room = (ui.available_width() - window_controls.topbar_width).max(0.0);
            // A phone's player bar holds the pane tiles instead.
            let panes = if super::player_bar::stacked(width) {
                PANE_TILES
            } else {
                pane_tiles_fit(search_room, controls, badges(false, false))
            };
            let shown_panes = if super::player_bar::stacked(width) {
                0
            } else {
                panes
            };
            let controls = controls + pane_tiles_width(shown_panes);
            // What sits before the field: the page padding, the navigation
            // buttons, and any window buttons. The panels beside the page
            // keep room for it (`least_width`).
            // Without the undo arrows, which give way before the bar would
            // need more room than it does without them.
            let lead = width - ui.available_width() + window_controls.topbar_width
                - if arrows { UNDO_ARROWS_WIDTH } else { 0.0 };
            ui.ctx().data_mut(|data| data.insert_temp(lead_id(), lead));
            // The versions give way first, before the badges lose their
            // labels: they show only where everything fits with them.
            let with_version = topbar_fit(
                search_room,
                controls,
                badges(true, true),
                badges(false, false),
            );
            let show_version =
                (version_galley.is_some() || meter_galley.is_some()) && with_version.labels;
            let fit = if show_version {
                with_version
            } else {
                topbar_fit(
                    search_room,
                    controls,
                    badges(true, false),
                    badges(false, false),
                )
            };
            let search_width = fit.search;
            // On the Settings page the box can search the settings instead.
            if matches!(app.page(), Page::Settings) && app.settings.settings_search_in_topbar {
                let filter_id = super::settings::settings_filter_id();
                let mut filter = ui
                    .data(|data| data.get_temp::<String>(filter_id))
                    .unwrap_or_default();
                let response = super::widgets::search_field(
                    ui,
                    &palette,
                    app.locale,
                    egui::Id::new("topbar-settings-search"),
                    &mut filter,
                    &gettext(locale, "Search settings"),
                    search_width,
                );
                if app.search.focus_requested {
                    app.search.focus_requested = false;
                    response.request_focus();
                }
                if response.has_focus() && ui.input(|input| input.key_pressed(egui::Key::Escape)) {
                    response.surrender_focus();
                }
                ui.data_mut(|data| data.insert_temp(filter_id, filter));
            } else {
                let id = egui::Id::new("global-search");
                let before = app.search.query.clone();
                if app.search.focus_requested {
                    app.search.focus_requested = false;
                    // As in browsers, select the query on focus so typing replaces
                    // it. Apply the selection before the field draws: egui handles
                    // typed text inside `TextEdit::show`, so a character arriving
                    // this frame must already see the selection.
                    let mut state = egui::TextEdit::load_state(ui.ctx(), id).unwrap_or_default();
                    let end = app.search.query.chars().count();
                    if end > 0 {
                        state
                            .cursor
                            .set_char_range(Some(egui::text::CCursorRange::two(
                                egui::text::CCursor::new(0),
                                egui::text::CCursor::new(end),
                            )));
                        state.store(ui.ctx(), id);
                    }
                    ui.memory_mut(|memory| memory.request_focus(id));
                }
                let selected = egui::TextEdit::load_state(ui.ctx(), id)
                    .and_then(|state| state.cursor.char_range())
                    .is_some_and(|range| !range.is_empty());
                let response = super::widgets::search_field(
                    ui,
                    &palette,
                    app.locale,
                    id,
                    &mut app.search.query,
                    &gettext(locale, "What do you want to play?"),
                    search_width,
                );
                // Clear empties the field and hands it focus in the same frame.
                // Neither should leave the page: only typing a query does.
                let cleared = app.search.query.is_empty() && !before.is_empty();
                if response.gained_focus() && !cleared && !matches!(app.page(), Page::Search) {
                    app.actions.push(Action::Open(Page::Search));
                }
                if app.search.query != before {
                    // Typing over a selection, or emptying the field, starts a
                    // new query rather than editing the last one.
                    if selected || app.search.query.is_empty() {
                        app.actions.push(Action::EndSearchRun);
                    }
                    app.search.typed_at = Some(std::time::Instant::now());
                    if !cleared && !matches!(app.page(), Page::Search) {
                        app.actions.push(Action::Open(Page::Search));
                    }
                }
                if response.lost_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter)) {
                    let query = app.search.query.clone();
                    app.actions.push(Action::Search(query));
                }
                if response.has_focus() && ui.input(|input| input.key_pressed(egui::Key::Escape)) {
                    response.surrender_focus();
                }
            }

            // The pane tiles follow the field, the devices last, then, with
            // the player bar's mute tile hidden, the sleep timer's moon after
            // a gap; the rest of the buttons sit at the right end.
            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                if shown_panes > 0 {
                    ui.add_space(PANE_TILES_GAP);
                    lead_tiles(app, ui, shown_panes);
                }
                if moon {
                    ui.add_space(SLEEP_GAP);
                    super::player_bar::sleep_tile(app, ui, ICON_BUTTON_SIZE);
                }
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.add_space(window_controls.topbar_width);
                ui.add_space(super::widgets::PAGE_PADDING);
                // Account.
                let (name, avatar) = app
                    .user
                    .as_ref()
                    .map(|user| {
                        (
                            user.shown_name().into_owned(),
                            user.shown_image(app.art_px(28.0)),
                        )
                    })
                    .unwrap_or_default();
                let (rect, response) =
                    ui.allocate_exact_size(Vec2::splat(AVATAR_SIZE), Sense::click());
                let account_label = if name.is_empty() {
                    gettext(locale, "Account")
                } else {
                    name.as_str().into()
                };
                response.widget_info(|| {
                    egui::WidgetInfo::labeled(
                        egui::WidgetType::Button,
                        ui.is_enabled(),
                        &account_label,
                    )
                });
                if ui.is_rect_visible(rect) {
                    let fill = if response.hovered() || response.has_focus() {
                        palette.surface_hover
                    } else {
                        palette.surface
                    };
                    ui.painter().circle_filled(rect.center(), 18.0, fill);
                    let inner = egui::Rect::from_center_size(rect.center(), Vec2::splat(28.0));
                    match avatar.as_deref() {
                        Some(url) => super::widgets::paint_cover(
                            ui,
                            &palette,
                            Some(url),
                            inner,
                            14.0,
                            Icon::User,
                            Some(app.backend.art()),
                        ),
                        None => {
                            let initial = name
                                .chars()
                                .next()
                                .unwrap_or('?')
                                .to_uppercase()
                                .to_string();
                            ui.painter()
                                .circle_filled(inner.center(), 14.0, palette.accent);
                            ui.painter().text(
                                inner.center(),
                                egui::Align2::CENTER_CENTER,
                                initial,
                                theme::bold(13.0),
                                palette.on_accent,
                            );
                        }
                    }
                }
                theme::focus_ring(ui, &response);
                let response = response.on_hover_text(&name);
                egui::Popup::menu(&response)
                    .frame(super::widgets::menu_frame(&palette))
                    .align(egui::RectAlign::BOTTOM_END)
                    .show(|ui| {
                        ui.set_width(200.0);
                        ui.add_space(4.0);
                        // The plan sits right under the name, as one block:
                        // a row of its own each would put a control's height
                        // between them (#1038).
                        ui.horizontal(|ui| {
                            ui.add_space(10.0);
                            ui.vertical(|ui| {
                                ui.spacing_mut().item_spacing.y = 2.0;
                                theme::text(ui, &name, theme::semibold(14.0), palette.text);
                                if let Some(product) =
                                    app.user.as_ref().and_then(|user| user.product.clone())
                                {
                                    theme::text(
                                        ui,
                                        capitalize(&product),
                                        theme::regular(12.0),
                                        palette.secondary,
                                    );
                                }
                            });
                        });
                        super::widgets::menu_separator(ui, &palette);
                        // The pane tiles the bar had no room for.
                        if panes < PANE_TILES {
                            pane_menu_items(app, ui, panes);
                            super::widgets::menu_separator(ui, &palette);
                        }
                        if super::widgets::menu_item(
                            ui,
                            &palette,
                            Some(Icon::House),
                            &gettext(locale, "Home"),
                        ) {
                            app.actions.push(Action::Open(Page::Home));
                        }
                        if super::widgets::menu_item(
                            ui,
                            &palette,
                            Some(Icon::Settings),
                            &gettext(locale, "Settings"),
                        ) {
                            app.actions.push(Action::Open(Page::Settings));
                        }
                        if super::widgets::menu_item(
                            ui,
                            &palette,
                            Some(Icon::Gamepad),
                            &gettext(locale, "Guessing game"),
                        ) {
                            app.actions.push(Action::OpenGame(None));
                        }
                        // Vacuum, one click away, saying whether it is on.
                        let vacuum = app.settings.vacuum.on;
                        if super::widgets::menu_item(
                            ui,
                            &palette,
                            Some(if vacuum { Icon::EyeOff } else { Icon::Eye }),
                            // A phone has no keys to name.
                            &match (vacuum, cfg!(target_os = "android")) {
                                (true, false) => gettext(locale, "Vacuum is on (Alt+Shift+D)"),
                                (false, false) => gettext(locale, "Vacuum is off (Alt+Shift+D)"),
                                (true, true) => gettext(locale, "Vacuum is on"),
                                (false, true) => gettext(locale, "Vacuum is off"),
                            },
                        ) {
                            app.actions.push(Action::SetVacuum(!vacuum));
                        }
                        if !cfg!(target_os = "android")
                            && super::widgets::menu_item(
                                ui,
                                &palette,
                                Some(Icon::Info),
                                &gettext(locale, "Keyboard shortcuts"),
                            )
                        {
                            app.actions
                                .push(Action::ShowDialog(crate::model::Dialog::Shortcuts));
                        }
                        super::widgets::menu_separator(ui, &palette);
                        if super::widgets::menu_item(
                            ui,
                            &palette,
                            Some(Icon::LogOut),
                            &gettext(locale, "Sign out"),
                        ) {
                            app.actions.push(Action::SignOut);
                        }
                    });
                if !app.network_reachable {
                    ui.add_space(4.0);
                    let (rect, response) =
                        ui.allocate_exact_size(Vec2::splat(ICON_BUTTON_SIZE), Sense::hover());
                    if ui.is_rect_visible(rect) {
                        let fill = if response.hovered() {
                            if palette.dark {
                                egui::Color32::from_rgb(38, 110, 205)
                            } else {
                                egui::Color32::from_rgb(66, 133, 244)
                            }
                        } else if palette.dark {
                            egui::Color32::from_rgb(28, 92, 178)
                        } else {
                            egui::Color32::from_rgb(41, 121, 255)
                        };
                        ui.painter().circle_filled(rect.center(), 14.5, fill);
                        theme::paint_icon(
                            ui,
                            Icon::WifiOff,
                            rect,
                            ICON_BUTTON_ICON,
                            egui::Color32::WHITE,
                        );
                    }
                    response.on_hover_text(gettext(
                        locale,
                        "Sirensong is offline. Reconnecting automatically when connection returns.",
                    ));
                }
                ui.add_space(4.0);
                if theme::icon_button(
                    ui,
                    Icon::Settings,
                    ICON_BUTTON_ICON,
                    palette.secondary,
                    palette.text,
                    &gettext(locale, "Settings"),
                )
                .clicked()
                {
                    app.actions.push(Action::Open(Page::Settings));
                }
                // A phone's build leaves MilkDrop out.
                if !cfg!(target_os = "android")
                    && app.visualizers_available()
                    && theme::icon_button(
                        ui,
                        Icon::AudioLines,
                        ICON_BUTTON_ICON,
                        if app.settings.milkdrop_open {
                            palette.accent
                        } else {
                            palette.secondary
                        },
                        palette.text,
                        super::keys::platform_shortcut(
                            &gettext(locale, "MilkDrop visualizer (Ctrl+Shift+K)"),
                            &gettext(locale, "MilkDrop visualizer (Cmd+Shift+K)"),
                        ),
                    )
                    .clicked()
                {
                    app.actions.push(Action::ToggleWinampMilkdrop);
                }
                // A phone has one window and no mini player.
                if !cfg!(target_os = "android")
                    && theme::icon_button(
                        ui,
                        Icon::Shrink,
                        ICON_BUTTON_ICON,
                        palette.secondary,
                        palette.text,
                        super::keys::platform_shortcut(
                            &gettext(locale, "Mini player (Ctrl+M)"),
                            &gettext(locale, "Mini player (Cmd+Shift+M)"),
                        ),
                    )
                    .clicked()
                {
                    app.actions.push(Action::ToggleWinampWindow);
                }
                // A quiet spinner once the app has been at something in the
                // background for a while, long enough that fast requests
                // never flash it.
                if let Some(activity) = activity {
                    let hint = match activity {
                        BackgroundActivity::Library => gettext(locale, "Updating your library…"),
                        BackgroundActivity::Updates => gettext(locale, "Checking for updates…"),
                        BackgroundActivity::Spotify => gettext(locale, "Waiting for Spotify…"),
                    };
                    theme::spinner(ui, SPINNER_SIZE, palette.secondary)
                        .on_hover_text(hint.as_ref());
                }
                // Where playback is.
                if let Some(galley) = device_galley {
                    let device = galley.text().to_owned();
                    let response = badge(
                        ui,
                        &palette,
                        device_icon,
                        galley,
                        DEVICE_BADGE_PADDING,
                        fit.labels,
                    );
                    // Without its label the badge still has to say where
                    // playback went.
                    let response = if fit.labels {
                        response
                    } else {
                        response.on_hover_text(device)
                    };
                    ui.ctx().data_mut(|data| {
                        data.insert_temp(
                            egui::Id::new(crate::ui::devices::BADGE_RECT_ID),
                            response.rect,
                        )
                    });
                    if response.clicked() {
                        crate::ui::devices::opened_from(
                            ui.ctx(),
                            crate::ui::devices::BADGE_RECT_ID,
                        );
                        app.actions.push(Action::ToggleDevicesPopup);
                    }
                }
                // A newer release. Most people never visit a releases page,
                // so the app says so, quietly, until they do.
                if let (Some(galley), Some(update)) = (update_galley, update)
                    && badge(
                        ui,
                        &palette,
                        Icon::Info,
                        galley,
                        UPDATE_BADGE_PADDING,
                        fit.labels,
                    )
                    .on_hover_text(
                        // Translators: {version} is a version number such as 1.2.0.
                        gettext(locale, "Version {version} is available.")
                            .replace("{version}", &update.version),
                    )
                    .clicked()
                {
                    app.actions.push(Action::ShowUpdate);
                }
                if let Some(galley) = meter_galley
                    && let Some((sent, limit)) = meter
                    && show_version
                {
                    let text = galley.text().to_owned();
                    let bar_room = if meter_bar { METER_BAR_WIDTH + 6.0 } else { 0.0 };
                    let (rect, response) = ui.allocate_exact_size(
                        vec2(galley.size().x + bar_room, galley.size().y),
                        Sense::hover(),
                    );
                    response.widget_info(|| {
                        egui::WidgetInfo::labeled(egui::WidgetType::Label, true, &text)
                    });
                    if let Some(limit) = limit.filter(|_| meter_bar) {
                        let bar = egui::Rect::from_min_size(
                            pos2(rect.min.x, rect.center().y - 2.0),
                            vec2(METER_BAR_WIDTH, 4.0),
                        );
                        ui.painter()
                            .rect_filled(bar, 2.0, palette.dim.gamma_multiply(0.35));
                        let share = (sent as f32 / limit as f32).min(1.0);
                        ui.painter().rect_filled(
                            egui::Rect::from_min_size(bar.min, vec2(METER_BAR_WIDTH * share, 4.0)),
                            2.0,
                            palette.accent,
                        );
                    }
                    ui.painter().galley(
                        pos2(rect.max.x - galley.size().x, rect.min.y),
                        galley,
                        palette.dim,
                    );
                    response.on_hover_text(match limit {
                        Some(limit) => gettext(
                            locale,
                            "Sent to Spotify this quarter hour: {sent}. 100% is {limit}, how many had been sent in a quarter hour when Spotify last refused one.",
                        )
                        .replace("{sent}", &sent.to_string())
                        .replace("{limit}", &limit.to_string()),
                        None => gettext(
                            locale,
                            "Sent to Spotify this quarter hour. Spotify hasn't refused a request on record yet, so there is no 100% to count toward.",
                        )
                        .into(),
                    });
                }
                // The version, and the request counter that gives way with
                // it, come first from the middle of the bar, beside the
                // update badge and left of the mini player button.
                if let Some(galley) = version_galley
                    && show_version
                {
                    let text = galley.text().to_owned();
                    let (rect, response) =
                        ui.allocate_exact_size(galley.size(), egui::Sense::hover());
                    response.widget_info(|| {
                        egui::WidgetInfo::labeled(egui::WidgetType::Label, true, &text)
                    });
                    ui.painter().galley(rect.min, galley, palette.dim);
                }
            });
        },
    );
}

/// What the tiles open, in the order they give way from the end: the
/// devices list last, then lyrics, the queue and listening activity.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Pane {
    Devices,
    Lyrics,
    Queue,
    Friends,
}

const PANES: [Pane; PANE_TILES] = [Pane::Devices, Pane::Lyrics, Pane::Queue, Pane::Friends];

impl Pane {
    fn icon(self, app: &App) -> Icon {
        match self {
            // Playing elsewhere, the tile shows that device's own icon.
            Pane::Devices => remote_device(app)
                .and_then(|now| now.device_kind)
                .as_deref()
                .map_or(Icon::Speaker, crate::ui::devices::device_icon),
            Pane::Lyrics => Icon::Mic,
            Pane::Queue => Icon::ListVideo,
            Pane::Friends => Icon::Users,
        }
    }

    fn name(self, locale: crate::i18n::Locale) -> std::borrow::Cow<'static, str> {
        match self {
            Pane::Devices => gettext(locale, "Connect to a device"),
            Pane::Lyrics => gettext(locale, "Lyrics"),
            Pane::Queue => gettext(locale, "Queue"),
            Pane::Friends => gettext(locale, "Listening activity"),
        }
    }

    /// Pressed in: its pane is open, or, for the devices, the music plays
    /// on another device.
    fn open(self, app: &App) -> bool {
        match self {
            Pane::Devices => remote_device(app).is_some(),
            Pane::Lyrics => app.show_lyrics_panel || app.lyrics_popout,
            Pane::Queue => app.show_queue_panel || matches!(app.page(), Page::Queue),
            Pane::Friends => app.show_friends_panel,
        }
    }

    /// Settings hide its pane on this phone, so nothing offers it.
    fn hidden(self, app: &App) -> bool {
        let panel = match self {
            Pane::Devices => return false,
            Pane::Lyrics => crate::settings::SidePanel::Lyrics,
            Pane::Queue => crate::settings::SidePanel::Queue,
            Pane::Friends => crate::settings::SidePanel::Friends,
        };
        super::phone::panes::hides(app, panel)
    }

    fn toggle(self) -> Action {
        match self {
            Pane::Devices => Action::ToggleDevicesPopup,
            Pane::Lyrics => Action::ToggleLyricsPanel,
            Pane::Queue => Action::ToggleQueuePanel,
            Pane::Friends => Action::ToggleFriendsPanel,
        }
    }
}

/// What plays on another device, if anything does.
fn remote_device(app: &App) -> Option<crate::app::NowPlaying> {
    app.now_playing()
        .filter(|now| !now.local && !app.targets_own_soloist())
}

/// Menu items for the tiles from `shown` on, the ones the bar had no room
/// for.
fn pane_menu_items(app: &mut App, ui: &mut egui::Ui, shown: usize) {
    let palette = app.palette;
    for pane in &PANES[shown.min(PANE_TILES)..] {
        if pane.hidden(app) {
            continue;
        }
        if super::widgets::menu_item(ui, &palette, Some(pane.icon(app)), &pane.name(app.locale)) {
            app.actions.push(pane.toggle());
        }
    }
}

/// The top bar's first `count` tiles, laid left to right so the one that
/// gives way first stands furthest from the devices tile, which comes last.
fn lead_tiles(app: &mut App, ui: &mut egui::Ui, count: usize) {
    for &pane in PANES[..count.min(PANE_TILES)].iter().rev() {
        tile(app, ui, pane, ICON_BUTTON_SIZE);
    }
}

/// A narrow window's tiles for the side panes, in its player bar beside its
/// own devices tile, laid from the right: lyrics, the queue, listening
/// activity, the first `count` of them, `side` across.
pub(super) fn pane_tiles(app: &mut App, ui: &mut egui::Ui, side: f32, count: usize) {
    for &pane in PANES[1..].iter().take(count) {
        tile(app, ui, pane, side);
    }
}

/// One tile, pressed in while its pane is open.
fn tile(app: &mut App, ui: &mut egui::Ui, pane: Pane, side: f32) {
    if pane.hidden(app) {
        return;
    }
    let palette = app.palette;
    let response = theme::tile_button(
        ui,
        &palette,
        pane.icon(app),
        side,
        if pane.open(app) {
            theme::Tile::On
        } else {
            theme::Tile::Off
        },
        &pane.name(app.locale),
    );
    if matches!(pane, Pane::Devices) {
        let name = pane.name(app.locale);
        response.widget_info(|| {
            egui::WidgetInfo::labeled(egui::WidgetType::Button, ui.is_enabled(), &name)
        });
        // The list opens under the tile it was opened from.
        ui.ctx().data_mut(|data| {
            data.insert_temp(
                egui::Id::new(crate::ui::devices::BUTTON_RECT_ID),
                response.rect,
            )
        });
        if response.clicked() {
            crate::ui::devices::opened_from(ui.ctx(), crate::ui::devices::BUTTON_RECT_ID);
        }
    }
    if response.clicked() {
        app.actions.push(pane.toggle());
    }
    // A dragged song dropped on the queue tile queues it, same as the
    // "Add to queue" menu item.
    if matches!(pane, Pane::Queue)
        && let Some(track) = response.dnd_release_payload::<crate::model::DragTrack>()
    {
        app.actions.push(Action::QueueMany {
            songs: track
                .items
                .iter()
                .map(|item| (item.uri().to_string(), item.name().to_string()))
                .collect(),
        });
    }
}

fn capitalize(text: &str) -> String {
    let mut chars = text.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
        None => String::new(),
    }
}

#[cfg(test)]
mod topbar_fit_tests {
    use super::*;

    /// Refresh stands between back and forward (round 177), the undo arrows
    /// after them; a narrow bar keeps back and forward alone, as before.
    #[test]
    fn refresh_stands_between_back_and_forward() {
        assert!(matches!(
            nav_order(true),
            [Nav::Back, Nav::RefreshAll, Nav::Forward, Nav::Undo, Nav::Redo]
        ));
        assert!(matches!(nav_order(false), [Nav::Back, Nav::Forward]));
    }

    // What the badges measure on a bar showing "Playing on MacBook de Luis"
    // and "Update to 0.7.1", each including the spacing before it.
    const DEVICE: f32 = ITEM_SPACING + 176.0;
    const UPDATE: f32 = ITEM_SPACING + 152.0;
    // Collapsed, a badge is a square chip as tall as its text.
    const CHIP: f32 = ITEM_SPACING + 15.0 + BADGE_PADDING_Y;

    /// The narrowest bar the app can produce: a 760 px window, its sidebar,
    /// and the navigation buttons all taken out.
    const NARROWEST_BAR: f32 = 398.0;

    fn right_end(room: f32, labelled: f32, icons: f32) -> f32 {
        let fit = topbar_fit(room, RIGHT_CONTROLS_WIDTH, labelled, icons);
        let badges = if fit.labels { labelled } else { icons };
        RIGHT_CONTROLS_WIDTH + badges - (room - fit.search)
    }

    #[test]
    fn a_wide_bar_keeps_the_field_it_always_had() {
        let fit = topbar_fit(2000.0, RIGHT_CONTROLS_WIDTH, DEVICE + UPDATE, CHIP * 2.0);
        assert_eq!(fit.search, SEARCH_MAX);
        assert!(fit.labels);
        // Half the room, as before, while half still fits.
        let fit = topbar_fit(700.0, RIGHT_CONTROLS_WIDTH, 0.0, 0.0);
        assert_eq!(fit.search, 350.0);
    }

    #[test]
    fn the_right_end_never_reaches_over_the_search_field() {
        let mut room = NARROWEST_BAR;
        while room <= 2400.0 {
            for (labelled, icons) in [
                (0.0, 0.0),
                (DEVICE, CHIP),
                (UPDATE, CHIP),
                (DEVICE + UPDATE, CHIP * 2.0),
            ] {
                let over = right_end(room, labelled, icons);
                assert!(
                    over <= 0.0,
                    "badges overlap the field by {over} px on a {room} px bar"
                );
            }
            room += 1.0;
        }
    }

    #[test]
    fn a_right_panel_can_narrow_search_after_the_badges_collapse() {
        let room = RIGHT_CONTROLS_WIDTH + CHIP * 2.0 + 100.0;
        let fit = topbar_fit(room, RIGHT_CONTROLS_WIDTH, DEVICE + UPDATE, CHIP * 2.0);
        assert!(!fit.labels);
        assert_eq!(fit.search, 100.0);
        assert_eq!(right_end(room, DEVICE + UPDATE, CHIP * 2.0), 0.0);
    }

    #[test]
    fn a_narrow_bar_trades_the_badge_labels_for_their_icons() {
        assert!(topbar_fit(1400.0, RIGHT_CONTROLS_WIDTH, DEVICE, CHIP).labels);
        // The 1080 px window of the report that started this.
        assert!(topbar_fit(952.0, RIGHT_CONTROLS_WIDTH, DEVICE + UPDATE, CHIP * 2.0).labels);
        assert!(!topbar_fit(NARROWEST_BAR, RIGHT_CONTROLS_WIDTH, DEVICE, CHIP).labels);
    }

    /// At the least width the panels leave it, the bar still holds the
    /// spinner and both badges beside the narrowest field (#624).
    #[test]
    fn the_least_width_holds_every_control_beside_the_field() {
        let lead = LEAD_GUESS;
        let room = least_width_after(lead) - lead;
        let controls = RIGHT_CONTROLS_WIDTH + SLEEP_WIDTH + SPINNER_SIZE + ITEM_SPACING;
        let fit = topbar_fit(room, controls, DEVICE + UPDATE, CHIP * 2.0);
        assert!(!fit.labels);
        assert_eq!(fit.search, SEARCH_MIN);
        assert!(controls + CHIP * 2.0 + fit.search <= room);
    }

    /// The undo arrows show in an ordinary window and give way in a narrow
    /// one before anything else does, so the narrowest bar is what it was.
    #[test]
    #[cfg(not(target_os = "android"))]
    fn the_undo_arrows_give_way_before_anything_else() {
        let least = least_width_after(LEAD_GUESS);
        assert!(!undo_arrows_fit(least, least));
        assert!(!undo_arrows_fit(least + UNDO_ARROWS_WIDTH, least));
        assert!(undo_arrows_fit(1200.0, least));
        // Where they show, every tile and a readable field still fit beside them.
        let width = (0..2000)
            .map(|w| w as f32)
            .find(|&w| undo_arrows_fit(w, least))
            .unwrap();
        let controls = RIGHT_CONTROLS_WIDTH + SLEEP_WIDTH + SPINNER_SIZE + ITEM_SPACING;
        let room = width - LEAD_GUESS - UNDO_ARROWS_WIDTH;
        assert_eq!(pane_tiles_fit(room, controls, CHIP * 2.0), PANE_TILES);
    }

    /// The tiles stay while the field stays readable beside them,
    /// Listening activity giving way first and the devices last, and the narrowest bar keeps the
    /// field it had before they came.
    #[test]
    fn the_pane_tiles_give_way_before_the_field_does() {
        assert_eq!(
            pane_tiles_fit(1200.0, RIGHT_CONTROLS_WIDTH, CHIP * 2.0),
            PANE_TILES
        );
        assert_eq!(
            pane_tiles_fit(NARROWEST_BAR, RIGHT_CONTROLS_WIDTH, CHIP * 2.0),
            0
        );
        let mut last = 0;
        let mut room = NARROWEST_BAR;
        while room <= 2400.0 {
            let count = pane_tiles_fit(room, RIGHT_CONTROLS_WIDTH, CHIP * 2.0);
            assert!(count >= last, "fewer tiles on a wider bar at {room}");
            if count > 0 {
                let field = room - RIGHT_CONTROLS_WIDTH - pane_tiles_width(count) - CHIP * 2.0;
                assert!(field >= SEARCH_FLOOR, "{field} at {room}");
            }
            last = count;
            room += 1.0;
        }
        assert_eq!(last, PANE_TILES);
    }

    #[test]
    fn the_field_stays_readable_however_tight_the_bar_gets() {
        let mut room = NARROWEST_BAR;
        while room <= 2400.0 {
            let fit = topbar_fit(room, RIGHT_CONTROLS_WIDTH, DEVICE + UPDATE, CHIP * 2.0);
            assert!(fit.search >= SEARCH_FLOOR, "field is {} px", fit.search);
            assert!(fit.search <= SEARCH_MAX);
            room += 1.0;
        }
    }
}
