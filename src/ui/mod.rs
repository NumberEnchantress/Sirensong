//! Window layout: panels, overlays, keyboard shortcuts.

use std::sync::Arc;

pub mod artist;
pub mod collection;
pub(crate) mod colours;
pub(crate) mod devices;
mod dialogs;
pub(crate) mod friends;
pub mod game;
pub mod home;
pub(crate) mod item_colour;
pub(crate) mod keys;
pub mod library;
pub mod login;
pub(crate) mod lyrics;
pub(crate) mod lyrics_edit;
pub mod new_releases;
mod panes;
pub mod phone;
mod picker;
pub mod player_bar;
pub mod playlist_map;
mod prerelease;
pub mod queue;
pub mod radio;
pub mod search;
pub mod settings;
pub mod show;
pub mod sidebar;
pub mod skin_cards;
mod soloist;
pub mod theme_editor;
pub mod topbar;
pub(crate) mod update;
pub mod widgets;
pub mod winamp;

use egui::{Align2, Color32, Context, CornerRadius, Frame, Id, Margin, Rect, Stroke, vec2};

use crate::api::models::pick_image;
use crate::app::App;
use crate::backend::AuthStatus;
use crate::model::{Action, Loadable, Page, Toast, ToastKind};
use crate::settings::{PanelEdge, PanelPlace, SidePanel, side_panel_places};
use crate::theme::{self, Icon};

pub fn show(app: &mut App, ui: &mut egui::Ui) {
    let ctx = ui.ctx().clone();
    let ctx = &ctx;
    app.end_hidden_paint(ctx);
    colours::escape_ticks(app, ctx);
    keys::escape_paint(app, ctx);
    keys::handle(app, ctx);
    phone::panes::close_overlay(app, ctx);
    for path in winamp::dropped_skins(ctx) {
        app.actions.push(Action::InstallSkin(path));
    }
    let signed_in = app.is_connected() && app.user.is_some();
    let connecting = matches!(app.auth, AuthStatus::Connecting | AuthStatus::Starting)
        || (app.is_connected() && app.user.is_none());
    if !signed_in {
        player_bar::end_tint_session(ctx);
        item_colour::close_if_open(app, ctx);
        login::show(app, ui, connecting);
        update::show(app, ctx);
        toasts(app, ctx, 20.0);
        caption_buttons(ui, &app.palette, app.locale);
        fastframe_titlebar::resize(ui);
        return;
    }
    let soloist_view = app.soloist_view();
    if soloist_view != crate::app::SoloistView::App {
        player_bar::end_tint_session(ctx);
        item_colour::close_if_open(app, ctx);
        if soloist_view == crate::app::SoloistView::Loading {
            login::show(app, ui, true);
        } else {
            soloist::onboarding(app, ui);
        }
        toasts(app, ctx, 20.0);
        caption_buttons(ui, &app.palette, app.locale);
        fastframe_titlebar::resize(ui);
        return;
    }
    #[cfg(feature = "milkdrop")]
    if app.immersive() {
        // Nothing the colour panel opened beside is on screen.
        item_colour::close_if_open(app, ctx);
        if lyrics::immersive(app, ui) {
            player_bar::show(app, ui);
        }
        lyrics::immersive_click(app, ui);
        devices::popup(app, ctx);
        dialogs::show(app, ctx);
        picker::show(app, ctx);
        toasts(
            app,
            ctx,
            player_bar::height(app, ctx) + 16.0,
        );
        return;
    }
    if titlebar_spans_window(cfg!(target_os = "macos"), fastframe_titlebar::enabled()) {
        fastframe_titlebar::drag(
            ui,
            Rect::from_min_size(
                ui.max_rect().min,
                vec2(
                    ui.max_rect().width(),
                    theme::top_bar_height() + theme::titlebar_inset(ui.ctx()),
                ),
            ),
        );
    }
    // On a phone the Now Playing sheet takes the whole screen, the bar too.
    let sheet = phone::panes::enabled() && app.now_playing_sheet;
    if sheet {
        phone::now_playing::show(app, ui);
    } else {
        player_bar::show(app, ui);
    }
    if sheet {
    } else if app.lyrics_fullscreen.is_some() {
        lyrics::fullscreen(app, ui);
    } else if phone::panes::enabled() {
        phone::panes::top_bar(app, ui);
        app.lyrics_selected &= app.show_lyrics_panel;
        phone::panes::show(app, ui);
    } else {
        topbar::panel(app, ui);
        app.lyrics_selected &= app.show_lyrics_panel;
        // Each edge's panels in their order, the first nearest the window's
        // edge; stacked, several stand side by side.
        for place in app.open_side_panels() {
            match place.panel {
                SidePanel::Library => sidebar::show(app, ui),
                SidePanel::Queue => queue::side_panel(app, ui),
                SidePanel::Lyrics => lyrics::side_panel(app, ui),
                SidePanel::Friends => friends::side_panel(app, ui),
            }
        }
        side_panel_grips(app, ui);
        central(app, ui);
    }
    keep_room_for_panels(app, ctx);
    devices::popup(app, ctx);
    item_colour::show(app, ctx);
    dialogs::show(app, ctx);
    picker::show(app, ctx);
    update::show(app, ctx);
    widgets::drag_ghost(ctx, &app.palette, app.locale);
    toasts(
        app,
        ctx,
        player_bar::height(app, ctx) + 16.0,
    );
    caption_buttons(ui, &app.palette, app.locale);
    fastframe_titlebar::resize(ui);
}

/// The main window's narrowest width with these panels open: their least
/// widths and the page's, and no less than the top bar over them.
fn main_min_width(bar: f32, sidebar: f32, side_panels: usize) -> f32 {
    let panels = side_panels as f32 * theme::SIDE_PANEL_MIN_WIDTH;
    (sidebar + panels + PAGE_MIN_WIDTH)
        .max(bar)
        .max(crate::window::MAIN_MIN_SIZE[0])
}

/// A pane being dragged by its grip: a side panel, or, with none, the page
/// in the middle.
#[derive(Clone, Copy, Debug, PartialEq)]
struct MovingPanel(Option<SidePanel>);

/// The id `panel` is drawn under now.
fn side_panel_id(app: &App, panel: SidePanel) -> &'static str {
    if panel == SidePanel::Library && app.library_pane_page().is_some() {
        sidebar::PAGE_PANEL
    } else if panel == SidePanel::Library && app.sidebar_map_shown() {
        sidebar::MAP_PANEL
    } else {
        panel.id()
    }
}

/// The least room the open panels drawn after `panel` need, so one nearer
/// the window's edge leaves them, and the page, their widths.
pub(crate) fn room_for_later_panels(app: &App, panel: SidePanel) -> f32 {
    app.open_side_panels()
        .into_iter()
        .skip_while(|place| place.panel != panel)
        .skip(1)
        .map(|place| match place.panel {
            SidePanel::Library => sidebar_min_width(app),
            _ => theme::SIDE_PANEL_MIN_WIDTH,
        })
        .sum()
}

/// The Library pane's least width: more while it holds a page.
pub(crate) fn sidebar_min_width(app: &App) -> f32 {
    if app.library_pane_page().is_some() {
        SIDEBAR_PAGE_MIN_WIDTH
    } else {
        SIDEBAR_MIN_WIDTH
    }
}

/// The egui panel for `panel`, at the edge of the window it stands at.
pub(crate) fn side_panel_at(app: &App, panel: SidePanel) -> egui::Panel {
    let edge = side_panel_places(&app.settings.side_panels)
        .into_iter()
        .find(|place| place.panel == panel)
        .map_or(PanelEdge::Right, |place| place.edge);
    match edge {
        PanelEdge::Left => egui::Panel::left(side_panel_id(app, panel)),
        PanelEdge::Right => egui::Panel::right(side_panel_id(app, panel)),
    }
}

/// Where a dragged side panel would land with the pointer at `x`: the edge
/// on the pointer's half of the window, its place among the `others` there
/// (counted from the window's edge), and the line where it would stand,
/// between `page`, the page's span, and the window's edge.
fn panel_landing(
    x: f32,
    window: Rect,
    page: Rect,
    others: &[(PanelPlace, Rect)],
) -> (PanelEdge, usize, f32) {
    let edge = if x < window.center().x {
        PanelEdge::Left
    } else {
        PanelEdge::Right
    };
    let there: Vec<Rect> = others
        .iter()
        .filter(|(place, _)| place.edge == edge)
        .map(|(_, rect)| *rect)
        .collect();
    let index = there
        .iter()
        .filter(|rect| match edge {
            PanelEdge::Left => rect.center().x < x,
            PanelEdge::Right => rect.center().x > x,
        })
        .count();
    let line = match (edge, there.get(index)) {
        (PanelEdge::Left, Some(rect)) => rect.left(),
        (PanelEdge::Right, Some(rect)) => rect.right(),
        (PanelEdge::Left, None) => page.left(),
        (PanelEdge::Right, None) => page.right(),
    };
    (edge, index, line)
}

/// Where the page in the middle would land with the pointer at `x`: the
/// open panels it passes, the nearest first, the edge they then stand at,
/// and the line where the page would begin. The page has no place of its
/// own: it takes the room the panels leave, so moving it past a panel is
/// moving that panel to the other edge.
fn page_landing(
    x: f32,
    page: Rect,
    open: &[(PanelPlace, Rect)],
) -> (Vec<SidePanel>, PanelEdge, f32) {
    let right = x > page.center().x;
    let (from, to) = if right {
        (PanelEdge::Right, PanelEdge::Left)
    } else {
        (PanelEdge::Left, PanelEdge::Right)
    };
    // Each edge's panels come from the window's edge inwards.
    let passed: Vec<&(PanelPlace, Rect)> = open
        .iter()
        .rev()
        .filter(|(place, _)| place.edge == from)
        .take_while(|(_, rect)| {
            if right {
                x > rect.center().x
            } else {
                x < rect.center().x
            }
        })
        .collect();
    let line = match passed.last() {
        Some((_, rect)) if right => rect.right(),
        Some((_, rect)) => rect.left(),
        None => page.left(),
    };
    let passed = passed.iter().map(|(place, _)| place.panel).collect();
    (passed, to, line)
}

/// Where across the side pane's grip stands, and how big: at the top
/// centre of `panel`, unless that would stand on the row's arrows or its
/// buttons at the right (a narrow pane: round 181), then in the middle of
/// the room between them, as narrow as that asks, its dots whole.
fn grip_clear_of_row(panel: Rect, free: Option<egui::Rangef>) -> (f32, egui::Vec2) {
    let centre = panel.center().x;
    let Some(free) = free.filter(|free| free.span() > 0.0) else {
        return (centre, GRIP_SIZE);
    };
    let half = GRIP_SIZE.x / 2.0;
    if centre - half >= free.min && centre + half <= free.max {
        return (centre, GRIP_SIZE);
    }
    // A point clear of each.
    let wide = (free.span() - 2.0).clamp(GRIP_LEAST, GRIP_SIZE.x);
    (free.center(), vec2(wide, GRIP_SIZE.y))
}

/// A grip's least width: its dots and a little room.
const GRIP_LEAST: f32 = 2.0 * GRIP_DOT_STEP.x + 4.0;

/// A grip at the top of each open side panel, and of the page they stand
/// beside. Drag a panel's to the other half of the window to move it to
/// that edge, or along its own edge to change the order; drag the page's
/// past a panel to put the page on that panel's other side. While one
/// moves, a line marks where it would stand.
fn side_panel_grips(app: &mut App, ui: &mut egui::Ui) {
    use crate::i18n::gettext;
    let ctx = ui.ctx().clone();
    let window = ui.max_rect();
    let page = ui.available_rect_before_wrap();
    let open: Vec<(PanelPlace, Rect)> = app
        .open_side_panels()
        .into_iter()
        .filter_map(|place| {
            let id = Id::new(side_panel_id(app, place.panel));
            let rect = egui::PanelState::load(&ctx, id)?.outer_rect;
            Some((place, rect))
        })
        .collect();
    let palette = app.palette;
    // Translators: The handle at the top of the Library, Queue, Lyrics or Listening activity panel, dragged to move the panel to the other side of the window or beside another panel.
    let label = gettext(app.locale, "Move panel");
    let mut grips: Vec<(Option<SidePanel>, Rect)> = open
        .iter()
        .map(|(place, rect)| (Some(place.panel), *rect))
        .collect();
    if !open.is_empty() {
        // With panes after pane 1, its grip stands over pane 1.
        let middle = if app.extra_panes.is_empty() {
            None
        } else {
            panes::middle_rect(&ctx).filter(|rect| rect.width() > GRIP_SIZE.x)
        };
        grips.push((None, middle.unwrap_or(page)));
    }
    for (panel, rect) in grips {
        let ppp = ctx.pixels_per_point();
        let (centre, size) = match panel {
            Some(SidePanel::Library) => grip_clear_of_row(rect, sidebar::side_row_free(&ctx)),
            _ => (rect.center().x, GRIP_SIZE),
        };
        let grip = Rect::from_min_size(
            egui::pos2(
                ((centre - size.x / 2.0) * ppp).round() / ppp,
                ((rect.top() + 1.0) * ppp).round() / ppp,
            ),
            size,
        );
        let id = Id::new(("side-panel-grip", panel.map_or("page", SidePanel::id)));
        let mut child = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(grip)
                .layer_id(egui::LayerId::new(egui::Order::Foreground, id)),
        );
        let response = child
            .dnd_drag_source(id, MovingPanel(panel), |ui| {
                let (rect, response) = ui.allocate_exact_size(grip.size(), egui::Sense::hover());
                let colour = if response.hovered() {
                    palette.text
                } else {
                    palette.dim
                };
                let ppp = ui.ctx().pixels_per_point();
                for dot in grip_dots(rect.center(), ppp) {
                    ui.painter().circle_filled(dot, GRIP_DOT_RADIUS, colour);
                }
                response
            })
            .response;
        let label = label.clone();
        response.widget_info(move || {
            egui::WidgetInfo::labeled(egui::WidgetType::Button, true, label.clone())
        });
        // A pane holding a page has a button for this in its header, which
        // the Library's own has no room for.
        if panel == Some(SidePanel::Library) && app.library_pane_page().is_none() {
            let menu = child.interact(response.rect, id.with("menu"), egui::Sense::click());
            egui::Popup::menu(&menu)
                .frame(widgets::menu_frame(&palette))
                .show(|ui| {
                    if widgets::menu_item(
                        ui,
                        &palette,
                        Some(theme::Icon::ArrowLeftRight),
                        &gettext(app.locale, "Swap the panes"),
                    ) {
                        app.actions.push(Action::SwapLibraryPage);
                    }
                });
        }
        if response.hovered() {
            ctx.set_cursor_icon(egui::CursorIcon::Grab);
        }
    }
    // The Queue, its button and the map's nodes take whatever is let go over
    // them and drop what is not a song, all before this runs. So the panel
    // carried in the frame before counts in the one it is let go in.
    let carried_id = Id::new("side-panel-carried");
    let carried = egui::DragAndDrop::payload::<MovingPanel>(&ctx).map(|moving| *moving);
    let before = ctx.data_mut(|data| {
        let before = data.get_temp::<Option<MovingPanel>>(carried_id);
        data.insert_temp(carried_id, carried);
        before.flatten()
    });
    let let_go = ctx.input(|input| input.pointer.any_released());
    let Some(moving) = carried.or(before.filter(|_| let_go)) else {
        return;
    };
    let Some(pointer) = ctx.pointer_latest_pos() else {
        return;
    };
    let (moved, edge, index, line) = if let Some(panel) = moving.0 {
        let others: Vec<(PanelPlace, Rect)> = open
            .iter()
            .filter(|(place, _)| place.panel != panel)
            .copied()
            .collect();
        let (edge, index, line) = panel_landing(pointer.x, window, page, &others);
        (vec![panel], edge, index, line)
    } else {
        let (passed, edge, line) = page_landing(pointer.x, page, &open);
        let index = open.iter().filter(|(place, _)| place.edge == edge).count();
        (passed, edge, index, line)
    };
    ctx.set_cursor_icon(egui::CursorIcon::Grabbing);
    ctx.layer_painter(egui::LayerId::new(
        egui::Order::Foreground,
        Id::new("side-panel-landing"),
    ))
    .line_segment(
        [
            egui::pos2(line, window.top()),
            egui::pos2(line, window.bottom()),
        ],
        Stroke::new(3.0, palette.accent),
    );
    if let_go {
        egui::DragAndDrop::clear_payload(&ctx);
        // Several only when the page passed them: each stands next to the
        // page, after the one before it.
        for (after, panel) in moved.into_iter().enumerate() {
            app.actions.push(Action::PlaceSidePanel {
                panel,
                edge,
                index: index + after,
            });
        }
    }
}

/// The grip's size: two rows of three dots, in the panel's top margin.
pub(super) const GRIP_SIZE: egui::Vec2 = vec2(24.0, 10.0);
/// How far apart the grip's dots are, across and down, before rounding to
/// whole pixels.
const GRIP_DOT_STEP: egui::Vec2 = vec2(6.0, 4.0);
/// Each dot's radius.
pub(super) const GRIP_DOT_RADIUS: f32 = 1.2;

/// The grip's six dots around `centre`: each on the middle of a pixel and
/// the same whole number of pixels from the next, so they look even at any
/// scaling.
pub(super) fn grip_dots(centre: egui::Pos2, pixels_per_point: f32) -> [egui::Pos2; 6] {
    let ppp = pixels_per_point.max(0.1);
    let step = (GRIP_DOT_STEP * ppp).round().max(vec2(2.0, 2.0));
    let middle = egui::pos2((centre.x * ppp).floor() + 0.5, (centre.y * ppp).floor() + 0.5);
    let mut dots = [egui::Pos2::ZERO; 6];
    for (index, dot) in dots.iter_mut().enumerate() {
        let column = (index % 3) as f32 - 1.0;
        // Two rows, half a step either side of the middle, rounded down
        // to whole pixels so both rows sit on pixel middles.
        let row = if index < 3 {
            -(step.y / 2.0).floor()
        } else {
            step.y - (step.y / 2.0).floor()
        };
        *dot = egui::pos2(
            (middle.x + column * step.x) / ppp,
            (middle.y + row) / ppp,
        );
    }
    dots
}

/// The least the panels beside the page leave it. The top bar is over them
/// all, so the page needs no room for its controls.
pub(crate) const PAGE_MIN_WIDTH: f32 = 360.0;

/// The sidebar's narrowest width.
pub(crate) const SIDEBAR_MIN_WIDTH: f32 = 210.0;
/// The sidebar's narrowest width while it holds a page.
pub(crate) const SIDEBAR_PAGE_MIN_WIDTH: f32 = 300.0;

/// Raise the window's minimum width while the Queue or Lyrics panel is open,
/// so even at its narrowest the page beside the panels keeps the room its
/// top bar needs (#624), and lower it again once they close. Window managers
/// that tile ignore the minimum; the panels still give way there.
///
/// Full-screen lyrics draw no sidebar or side panel (an open queue becomes a
/// column inside them), so they ask for no room for them. A screen narrower
/// than the panels' minimum, such as a portrait monitor, then holds the
/// full-screen window without a minimum wider than itself (#783).
fn keep_room_for_panels(app: &App, ctx: &Context) {
    if crate::window::fixed_size() {
        return;
    }
    let panels = app.lyrics_fullscreen.is_none();
    let width = main_min_width(
        topbar::least_width(ctx),
        if panels && app.library_pane_shown() {
            sidebar_min_width(app)
        } else {
            0.0
        },
        if panels {
            app.open_side_panels()
                .iter()
                .filter(|place| place.panel != SidePanel::Library)
                .count()
        } else {
            0
        },
    )
    .round();
    let id = Id::new("main-min-width");
    let sent = ctx.data(|data| data.get_temp::<f32>(id));
    // The window starts at MAIN_MIN_SIZE, so there is nothing to send until
    // the panels need more.
    if sent.unwrap_or(crate::window::MAIN_MIN_SIZE[0]) != width {
        ctx.data_mut(|data| data.insert_temp(id, width));
        ctx.send_viewport_cmd(egui::ViewportCommand::MinInnerSize(vec2(
            width,
            crate::window::MAIN_MIN_SIZE[1],
        )));
    }
}

/// How a resizable side panel fits beside the page.
pub(crate) struct PanelFit {
    /// The widths the panel may take this frame.
    pub range: std::ops::RangeInclusive<f32>,
    /// Whether the room the page needs holds the panel under the width the
    /// person chose for it.
    pub yielding: bool,
}

/// Fit a side panel between `range` and the page beside it. The panel gives
/// up width, down to its minimum, so the page keeps `room_for_page`, the
/// least its top bar needs (#624). The width chosen for the panel stays in
/// the settings and comes back once the window widens again.
///
/// `room` is what the panel and everything after it share.
pub(crate) fn yielding_panel(
    ctx: &Context,
    id: &str,
    range: std::ops::RangeInclusive<f32>,
    chosen: f32,
    room: f32,
) -> PanelFit {
    // A phone pane: the panel fills it, and its width is nobody's choice.
    if let Some(width) = phone::panes::pane_width(ctx) {
        return PanelFit {
            range: width..=width,
            yielding: true,
        };
    }
    let (min, max) = range.into_inner();
    let max = max.min(room).max(min);
    let width = chosen.clamp(min, max);
    // egui remembers the width the panel last drew at. While nobody drags
    // its handle, hand it back the chosen width, either way: a resize made
    // elsewhere (the fullscreen queue column shares the queue width) shows
    // here too, and the panel never writes a stale width back over it.
    let id = Id::new(id);
    if !ctx.is_being_dragged(id.with("__resize"))
        && let Some(mut state) = egui::containers::panel::PanelState::load(ctx, id)
        && (state.outer_rect.width() - width).abs() > 0.5
    {
        state.outer_rect.set_width(width);
        ctx.data_mut(|data| data.insert_persisted(id, state));
    }
    PanelFit {
        range: min..=max,
        yielding: max < chosen - 0.5,
    }
}

/// Whether the person is dragging this panel's resize handle right now.
pub(crate) fn panel_dragged(ctx: &Context, id: &str) -> bool {
    phone::panes::pane_width(ctx).is_none() && ctx.is_being_dragged(Id::new(id).with("__resize"))
}

/// Whether a panel's new width is one the person chose: it moved while not
/// held back by the page, or by their own drag.
pub(crate) fn panel_width_chosen(ctx: &Context, id: &str, fit: &PanelFit) -> bool {
    !fit.yielding || panel_dragged(ctx, id)
}

/// Keeps the most recent loading preview of each metadata type available to
/// the loaded hero as an artwork fallback. The fixed typed slot bounds this to
/// one playlist, album, artist, and show instead of scanning known metadata on
/// every loaded frame.
fn loading_preview<T>(
    ctx: &Context,
    key: &str,
    details: &Loadable<T>,
    known: impl FnOnce() -> Option<T>,
) -> Option<Arc<T>>
where
    T: Send + Sync + 'static,
{
    let memory_id = Id::new("collection-loading-preview");
    let key = Id::new(key);
    if details.get().is_some() {
        ctx.data(|data| data.get_temp::<(Id, Arc<T>)>(memory_id))
            .filter(|(stored_key, _)| *stored_key == key)
            .map(|(_, preview)| preview)
    } else {
        let preview = known().map(Arc::new);
        ctx.data_mut(|data| match &preview {
            Some(preview) => {
                data.insert_temp(memory_id, (key, Arc::clone(preview)));
            }
            None => data.remove::<(Id, Arc<T>)>(memory_id),
        });
        preview
    }
}

fn page_tint(app: &mut App) -> Option<Color32> {
    let page = app.page().clone();
    let image = match &page {
        Page::Playlist(id) => app
            .playlist_pages
            .get(id)
            .and_then(|page| page.playlist.get())
            .or_else(|| app.known_playlist(id))
            .and_then(|playlist| pick_image(&playlist.images, 64))
            .map(str::to_string),
        Page::Album(id) => app
            .album_pages
            .get(id)
            .and_then(|page| page.album.get())
            .or_else(|| app.known_album(id))
            .and_then(|album| pick_image(&album.images, 64))
            .map(str::to_string),
        Page::Artist(id) => app
            .artist_pages
            .get(id)
            .and_then(|page| page.artist.get())
            .or_else(|| app.known_artist(id))
            .and_then(|artist| pick_image(&artist.images, 64))
            .map(str::to_string),
        Page::Show(id) => app
            .show_pages
            .get(id)
            .and_then(|page| page.show.get())
            .or_else(|| app.known_show(id))
            .and_then(|show| pick_image(&show.images, 64))
            .map(str::to_string),
        Page::Radio(seed) => pick_image(&app.radio_images(seed), 64).map(str::to_string),
        Page::LikedSongs => {
            return app
                .settings
                .accent_from_art
                .then_some(Color32::from_rgb(0x50, 0x38, 0xc8));
        }
        _ => None,
    };
    if !app.settings.accent_from_art && image.is_some() {
        return None;
    }
    match image {
        Some(url) => app.tint_for(Some(&url)).or_else(|| app.now_playing_tint()),
        None => app.now_playing_tint(),
    }
}

fn central(app: &mut App, ui: &mut egui::Ui) {
    egui::CentralPanel::default()
        .frame(Frame::new().fill(app.palette.window))
        .show(ui, |ui| {
            let before = app.actions.len();
            if app.extra_panes.is_empty() {
                middle_pane(app, ui);
            } else {
                panes::show(app, ui);
            }
            app.open_beside_the_middle(before);
            app.open_from_the_middle(before);
        });
}

/// Pane 1: the page in the middle, with its own row over it, as every other
/// pane has, over a page and over the Library alike (round 181).
fn middle_pane(app: &mut App, ui: &mut egui::Ui) {
    // A phone shows one pane at a time, and its bar has the buttons a row
    // would; its Library has its own header.
    if app.phone
        && (app.library_in_middle()
            || !app.library_pane_shown()
            || app.library_pane_page().is_none())
    {
        page_view(app, ui);
    } else {
        // Pane 1's row, as pane 2 has over a page, with the page under it.
        ui.add_space(4.0);
        sidebar::pane_row(app, ui, false);
        ui.add_space(4.0);
        let rest = ui.available_rect_before_wrap();
        let mut child = ui.new_child(egui::UiBuilder::new().id_salt("pane-1-page").max_rect(rest));
        child.set_clip_rect(rest.intersect(ui.clip_rect()));
        page_view(app, &mut child);
        ui.advance_cursor_after_rect(ui.available_rect_before_wrap());
    }
}

/// Whether a pane's Refresh button for `page` can be pressed, and its label:
/// it waits while the page is being read.
pub(super) fn refresh_button_state(app: &App, page: &Page) -> (bool, String) {
    if app.page_refreshing(page) {
        (false, crate::i18n::gettext(app.locale, "Refreshing…").into_owned())
    } else {
        // Translators: Button over a page in any pane: reads what that page shows from Spotify again. F5 is its key.
        (true, crate::i18n::gettext(app.locale, "Refresh (F5)").into_owned())
    }
}

/// The page `app.page()` names, filling `ui`: in the middle of the window,
/// or in the Library's pane.
pub(crate) fn page_view(app: &mut App, ui: &mut egui::Ui) {
    let palette = app.palette;
    let tint = page_tint(app);
    let in_library_pane = app.drawing_library_pane();
    let in_extra_pane = app.drawing_extra_pane();
    let pane = app.pane_salt();
    let rect = ui.max_rect();
    if ui.input(|input| {
        input.pointer.any_pressed()
            && input
                .pointer
                .interact_pos()
                .is_some_and(|at| rect.contains(at))
    }) {
        app.library_pane_keys = in_library_pane;
        app.extra_pane_keys = in_extra_pane;
    }
    let this_pane = match (in_extra_pane, in_library_pane) {
        (Some(index), _) => crate::model::Pane::Extra(index),
        (None, true) => crate::model::Pane::Library,
        (None, false) => crate::model::Pane::Middle,
    };
    app.pane_rects.push((this_pane, rect));
    let page = app.page().clone();
    let overview = matches!(
        page,
        Page::Home | Page::Library | Page::Search | Page::Settings | Page::Queue | Page::Game
    );
    // The wash belongs to the page's hero, so it scrolls away with
    // it. The page's offset is known once it has been laid out, so
    // the previous frame's serves.
    let scrolled_id = Id::new(("page-scrolled", page.encode(), pane));
    let scrolled = ui
        .ctx()
        .data(|data| data.get_temp::<f32>(scrolled_id))
        .unwrap_or(0.0);
    let countdown = matches!(&page, Page::Album(id)
        if app.album_pages.get(id).is_some_and(|page| page.prerelease.is_some()));
    // Countdown pages own their hero gradient. The generic artwork wash
    // otherwise leaves an unrelated color band behind the search bar.
    if !countdown && let Some((top, bottom)) = header_wash(&palette, overview, tint) {
        widgets::paint_vertical_gradient(ui, header_rect(rect, scrolled), top, bottom);
    }
    ui.spacing_mut().item_spacing = vec2(8.0, 6.0);
    // egui fades a scrolled page's edge into the panel's plain
    // colour, which shows as a pale band over a cover's tint; the
    // page casts a shadow under the header instead.
    ui.spacing_mut().scroll.fade.strength = 0.0;
    // One banner at a time: a song that will not play matters more
    // than a slow app, which waits its turn. The middle shows them.
    if app.dialog.is_none() && page != Page::Settings && !in_library_pane && in_extra_pane.is_none()
    {
        if app.soloist_waiting() {
            soloist::banner(app, ui);
        } else if app.audio_key_banner {
            audio_key_banner(app, ui);
        } else if let Some(pause) = app.backend.activity().paused() {
            pause_banner(app, ui, pause);
        } else if app.slow_banner {
            slow_banner(app, ui);
        }
    }
    let page_key = page.encode();
    // The Library scrolls its own rows, cards or map.
    if page == Page::Library {
        app.page_scroll = Some((page_key, 0.0));
        sidebar::in_the_middle(app, ui);
        return;
    }
    // A playlist come back to opens where it was, as in Spotify,
    // even while its rows are read again and it is briefly shorter.
    let remembers = matches!(page, Page::Playlist(_) | Page::LikedSongs);
    let arrived = app
        .page_scroll
        .as_ref()
        .is_none_or(|(at, _)| *at != page_key);
    if arrived {
        app.scroll_return = remembers
            .then(|| app.page_offsets.get(&page_key).copied())
            .flatten()
            .filter(|offset| *offset > 0.0)
            .map(|offset| (page_key.clone(), offset, 0));
    }
    // A wheel, a drag or a key while returning is the listener's own
    // scroll, which wins.
    let scrolled_by_hand = ui.input(|input| {
        input.pointer.primary_down()
            || input.events.iter().any(|event| {
                matches!(
                    event,
                    egui::Event::MouseWheel { .. } | egui::Event::Key { pressed: true, .. }
                )
            })
    });
    if scrolled_by_hand && !arrived {
        app.scroll_return = None;
    }
    let mut area = egui::ScrollArea::vertical()
        .id_salt(("page", &page_key))
        .auto_shrink([false, false]);
    if let Some((_, offset)) = app.restore_scroll.take().filter(|(at, _)| *at == page_key) {
        area = area.vertical_scroll_offset(offset);
        app.scroll_return = None;
    } else if let Some((_, offset, _)) = app
        .scroll_return
        .as_ref()
        .filter(|(at, _, _)| *at == page_key)
    {
        area = area.vertical_scroll_offset(*offset);
    }
    let scroll = crate::autoscroll::show(ui, area, egui::Vec2b::new(false, true), |ui| {
        Frame::new()
            .inner_margin(Margin {
                left: widgets::PAGE_PADDING as i8,
                right: widgets::PAGE_PADDING as i8,
                top: 16,
                bottom: 48,
            })
            .show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                if vacuum_notice(app, ui, &page) {
                    return;
                }
                match page {
                    // Drawn before the scroll area.
                    Page::Library => {}
                    Page::Home => home::show(app, ui),
                    Page::TopSongs => collection::top_songs(app, ui),
                    Page::LocalFiles => collection::local_files(app, ui),
                    Page::NewReleases => new_releases::page(app, ui),
                    Page::Search => search::show(app, ui),
                    Page::LikedSongs => collection::liked(app, ui),
                    Page::Albums | Page::Artists | Page::Podcasts | Page::Episodes => {
                        library::show(app, ui, page)
                    }
                    Page::Playlist(id) => collection::playlist(app, ui, &id),
                    Page::Album(id) => collection::album(app, ui, &id),
                    Page::Artist(id) => artist::show(app, ui, &id),
                    Page::Show(id) => show::show(app, ui, &id),
                    Page::Radio(seed) => radio::radio(app, ui, &seed),
                    Page::Queue => queue::page(app, ui),
                    Page::Settings => settings::show(app, ui),
                    Page::Game => game::show(app, ui),
                }
            });
        if app.dialog.is_none() && !app.show_devices && app.page_has_keys() {
            keys::scroll_page(ui);
        }
    });
    let now = scroll.state.offset.y;
    let waiting = songs_awaited(app, &page_key);
    match &mut app.scroll_return {
        // Held until the page is long enough to show the place, for
        // a few seconds at most once it has songs: at a start they
        // come only after signing in.
        Some((at, offset, frames)) if *at == page_key => {
            if !waiting {
                *frames += 1;
            }
            if (now - *offset).abs() < 1.0 || *frames > 300 {
                app.scroll_return = None;
            }
        }
        _ => {
            if remembers {
                app.page_offsets.insert(page_key.clone(), now);
            }
        }
    }
    app.page_scroll = Some((page_key, now));
    ui.ctx()
        .data_mut(|data| data.insert_temp(scrolled_id, scroll.state.offset.y));
    header_shadow(ui, scroll.inner_rect, scroll.state.offset.y, palette.dark);
    app.list_end = app.list_end_y.take().map(|y| {
        let view = scroll.inner_rect;
        let end = (y - view.top() + now - view.height() + JUMP_BELOW).max(0.0);
        (end, end >= view.height() * JUMP_WORTH)
    });
}

/// Whether a list's first songs are still to come, rather than here or
/// failed.
fn songs_awaited(app: &App, page: &str) -> bool {
    match Page::decode(page) {
        Some(Page::Playlist(id)) => app
            .playlist_pages
            .get(&id)
            .is_none_or(|page| !page.items.loaded_once && page.items.error.is_none()),
        Some(Page::LikedSongs) => {
            let liked = &app.library.liked;
            !liked.loaded_once && liked.error.is_none()
        }
        _ => false,
    }
}

/// How far a list's end has to be, in views, before the jump buttons are
/// worth their place.
const JUMP_WORTH: f32 = 0.5;
/// A jump button's size, and what shows below the one under the last song
/// after going there.
pub(crate) const JUMP_SIZE: f32 = 34.0;
const JUMP_BELOW: f32 = 12.0;

/// Which end of a playlist, or of Liked Songs, a jump button goes to.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Jump {
    Top,
    Bottom,
}

/// Whether the list on this page is long enough to have jump buttons.
pub(crate) fn jump_worth(app: &App) -> bool {
    app.list_end.is_some_and(|(_, worth)| worth)
}

/// A jump button around `center`, in the page, which scrolls with it: to the
/// list's top, or to its last song with the button below that in view. Dim
/// where there is nothing further to go to.
pub(crate) fn jump_button(app: &mut App, ui: &mut egui::Ui, center: egui::Pos2, jump: Jump) {
    use crate::i18n::gettext;
    let Some((end, true)) = app.list_end else {
        return;
    };
    let Some((page, at)) = app.page_scroll.clone() else {
        return;
    };
    let palette = app.palette;
    let (icon, label, target, there) = match jump {
        Jump::Top => (
            theme::Icon::ChevronUp,
            // Translators: A button below a playlist's last song: scrolls to its first.
            gettext(app.locale, "Jump to the top"),
            0.0,
            at < 1.0,
        ),
        Jump::Bottom => (
            theme::Icon::ChevronDown,
            // Translators: A button above a playlist's songs: scrolls to its last.
            gettext(app.locale, "Jump to the bottom"),
            end,
            at > end - 1.0,
        ),
    };
    let rect = Rect::from_center_size(center, vec2(JUMP_SIZE, JUMP_SIZE));
    let sense = if there {
        egui::Sense::hover()
    } else {
        egui::Sense::click()
    };
    let response = ui.interact(
        rect,
        Id::new(("jump", jump == Jump::Top, app.pane_salt())),
        sense,
    );
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, !there, &*label));
    let color = if there {
        palette.dim
    } else if response.hovered() || response.has_focus() {
        palette.text
    } else {
        palette.secondary
    };
    let fill = if response.hovered() && !there {
        palette.surface_hover
    } else {
        palette.surface
    };
    ui.painter()
        .circle(center, JUMP_SIZE / 2.0, fill, Stroke::new(1.0, palette.outline));
    theme::paint_icon(ui, icon, rect, 20.0, color);
    theme::focus_ring(ui, &response);
    if response.on_hover_text(label.as_ref()).clicked() {
        app.restore_scroll = Some((page, target));
        ui.ctx().request_repaint();
    }
}

/// The band under a list's last song, with the button to its top in the
/// middle. What a page shows after its songs comes below it.
pub(crate) fn jump_band(app: &mut App, ui: &mut egui::Ui) {
    let (rect, _) = ui.allocate_exact_size(
        vec2(ui.available_width(), JUMP_SIZE + 20.0),
        egui::Sense::hover(),
    );
    app.list_end_y = Some(rect.bottom());
    jump_button(app, ui, rect.center(), Jump::Top);
}

/// With Vacuum hiding pages about a person or popularity, draws the notice
/// in such a page's place, with Show anyway, and answers whether it did:
/// a playlist judged to be about a person or popularity, your top songs, and
/// a radio station, which is built around its seed.
fn vacuum_notice(app: &mut App, ui: &mut egui::Ui, page: &Page) -> bool {
    let Some(gate) = crate::vacuum::gate::current() else {
        return false;
    };
    if !gate.options.hide_pages || app.vacuum_shown_anyway.contains(&page.encode()) {
        return false;
    }
    let hidden = match page {
        Page::TopSongs | Page::Radio(_) => true,
        Page::Playlist(id) => {
            let owner = app
                .known_playlist(id)
                .and_then(|playlist| playlist.owner.id.clone());
            !gate.playlist_shown(id, owner.as_deref())
        }
        _ => false,
    };
    if !hidden {
        return false;
    }
    let palette = app.palette;
    ui.add_space(60.0);
    widgets::empty_state(
        ui,
        &palette,
        Icon::EyeOff,
        &crate::i18n::gettext(app.locale, "Hidden by Vacuum"),
        &crate::i18n::gettext(
            app.locale,
            "This page is about a person, or about what is popular.",
        ),
    );
    ui.add_space(12.0);
    ui.vertical_centered(|ui| {
        if theme::pill_button(
            ui,
            &palette,
            &crate::i18n::gettext(app.locale, "Show anyway"),
            false,
        )
        .clicked()
        {
            app.actions.push(Action::VacuumShowAnyway(page.encode()));
        }
    });
    true
}

/// Where the "Why?" link of the slow-app banner leads.
const SLOW_BANNER_GUIDE: &str = "https://spotifast.rocks/troubleshooting/#rate-limits";
/// Where the "Why?" link of the audio-key banner leads.
pub const AUDIO_KEY_GUIDE: &str = "https://spotifast.rocks/troubleshooting/#audio-key";

/// A strip under the top bar suggesting a personal app, after Spotify
/// told the shared app, which only listeners signed in before 0.14.2 still
/// use, that it sent too many requests. It stays put while the
/// page scrolls, and goes when it is closed.
fn slow_banner(app: &mut App, ui: &mut egui::Ui) {
    use crate::i18n::gettext;
    let locale = app.locale;
    banner(
        app,
        ui,
        &gettext(locale, "Spotify is being slow on the shared sign-in."),
        &gettext(
            locale,
            "Sirensong no longer offers the shared sign-in, and Spotify can stop accepting it at any time. Register Sirensong and you won't have to wait.",
        ),
        false,
        vec![
            (
                gettext(locale, "Register Sirensong"),
                Action::OpenPersonalAppSetup,
            ),
            (
                // Translators: a button that opens a page explaining why
                // the banner it sits in appeared.
                gettext(locale, "Why?"),
                Action::OpenUrl(SLOW_BANNER_GUIDE.into()),
            ),
        ],
        Some(Action::CloseSlowBanner),
    );
}

/// The guide's page on Spotify's Development Mode quota.
const QUOTA_GUIDE: &str =
    "https://spotifast.rocks/troubleshooting/#development-mode-quota-is-exhausted";

/// A strip under the top bar while requests to Spotify are held back: its
/// allowance for this app is used up, or it asked for a long wait. It says
/// when Sirensong tries again; what is loaded stays, and music plays on.
fn pause_banner(app: &mut App, ui: &mut egui::Ui, pause: crate::api::client::Pause) {
    use crate::i18n::gettext;
    let locale = app.locale;
    let left = pause
        .until
        .saturating_duration_since(std::time::Instant::now());
    let at = (jiff::Timestamp::now() + jiff::SignedDuration::from_secs(left.as_secs() as i64 + 1))
        .to_zoned(jiff::tz::TimeZone::system())
        .strftime("%H:%M")
        .to_string();
    // Gone by itself once the pause ends.
    ui.ctx()
        .request_repaint_after(left + std::time::Duration::from_millis(500));
    let (title, body) = if pause.quota && app.backend.activity().moved().is_some() {
        (
            gettext(locale, "Spotify's allowance for your app is used up."),
            // Translators: A banner while the setting Read more through the player's connection is in use. {time} is a time of day, such as 14:30.
            gettext(
                locale,
                "Until {time}, what Spotify refused is read through the player's connection, under Spotify's own app ID, as you chose in Settings. Music keeps playing.",
            )
            .replace("{time}", &at),
        )
    } else if pause.quota {
        (
            // Translators: A banner when Spotify's Development Mode quota for the listener's own Client ID is used up.
            gettext(locale, "Spotify's allowance for your app is used up."),
            // Translators: {time} is a time of day, such as 14:30.
            gettext(
                locale,
                "Sirensong has stopped asking Spotify for anything until {time}, when it tries again. What is loaded stays, and music keeps playing.",
            )
            .replace("{time}", &at),
        )
    } else {
        (
            // Translators: A banner when Spotify asked Sirensong to wait a long time before asking again.
            gettext(locale, "Spotify asked Sirensong to wait."),
            // Translators: {time} is a time of day, such as 14:30.
            gettext(
                locale,
                "Sirensong will ask Spotify again at {time}. What is loaded stays, and music keeps playing.",
            )
            .replace("{time}", &at),
        )
    };
    banner(
        app,
        ui,
        &title,
        &body,
        false,
        vec![(gettext(locale, "Why?"), Action::OpenUrl(QUOTA_GUIDE.into()))],
        None,
    );
}

/// A strip under the top bar after Spotify refused the key that decrypts a
/// song on this computer, offering another Spotify device, which fetches
/// its own audio, and the guide's explanation.
fn audio_key_banner(app: &mut App, ui: &mut egui::Ui) {
    use crate::i18n::gettext;
    let locale = app.locale;
    banner(
        app,
        ui,
        &gettext(
            locale,
            "Spotify won't let this computer play this song right now.",
        ),
        &gettext(
            locale,
            "Spotify refused the key that unlocks the audio. Sirensong can't fix that, but it sometimes clears up on its own. You can still play on your phone or another Spotify device.",
        ),
        false,
        vec![
            (
                gettext(locale, "Play on another device"),
                Action::PlayOnAnotherDevice,
            ),
            (
                gettext(locale, "Why?"),
                Action::OpenUrl(AUDIO_KEY_GUIDE.into()),
            ),
        ],
        Some(Action::CloseAudioKeyBanner),
    );
}

/// A notice under the top bar: a bold line, with a spinner while `busy`, a
/// sentence or two, its buttons with the main one first, and a close button
/// unless the notice goes by itself.
fn banner(
    app: &mut App,
    ui: &mut egui::Ui,
    title: &str,
    text: &str,
    busy: bool,
    buttons: Vec<(std::borrow::Cow<'static, str>, Action)>,
    close: Option<Action>,
) {
    use crate::i18n::gettext;
    let palette = app.palette;
    let locale = app.locale;
    Frame::new()
        .outer_margin(Margin {
            left: widgets::PAGE_PADDING as i8,
            right: widgets::PAGE_PADDING as i8,
            top: 0,
            bottom: 8,
        })
        .fill(palette.surface)
        .stroke(Stroke::new(1.0, palette.outline))
        .corner_radius(CornerRadius::same(theme::RADIUS))
        .inner_margin(Margin {
            left: 16,
            right: 6,
            top: 12,
            bottom: 12,
        })
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Min), |ui| {
                if let Some(close) = close
                    && theme::icon_button(
                        ui,
                        Icon::X,
                        16.0,
                        palette.secondary,
                        palette.text,
                        &gettext(locale, "Close banner"),
                    )
                    .clicked()
                {
                    app.actions.push(close);
                }
                ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| {
                    ui.spacing_mut().item_spacing = vec2(8.0, 4.0);
                    ui.horizontal(|ui| {
                        if busy {
                            theme::spinner(ui, 14.0, palette.accent);
                        }
                        ui.add(
                            egui::Label::new(
                                egui::RichText::new(title)
                                    .font(theme::bold(14.0))
                                    .color(palette.text),
                            )
                            .wrap(),
                        );
                    });
                    ui.add(
                        egui::Label::new(
                            egui::RichText::new(text)
                                .font(theme::regular(13.0))
                                .color(palette.secondary),
                        )
                        .wrap(),
                    );
                    if !buttons.is_empty() {
                        ui.add_space(6.0);
                        ui.horizontal_wrapped(|ui| {
                            for (index, (label, action)) in buttons.into_iter().enumerate() {
                                if theme::pill_button(ui, &palette, &label, index == 0).clicked() {
                                    app.actions.push(action);
                                }
                            }
                        });
                    }
                });
            });
        });
}

/// The gradient behind a page's header, top to bottom: the art's colour
/// blended into the window, stronger on a cover's own page than on an
/// overview, or else the palette's `tint` fading out, whose alpha is its
/// strength. `None` leaves the plain window.
fn header_wash(
    palette: &theme::Palette,
    overview: bool,
    art: Option<Color32>,
) -> Option<(Color32, Color32)> {
    if let Some(art) = art {
        let strength = if overview { 0.45 } else { 0.85 };
        return Some((blend(palette.window, art, strength), palette.window));
    }
    (palette.tint.a() > 0).then_some((palette.tint, Color32::TRANSPARENT))
}

/// Where the header's wash is painted: the top of the panel, moved up by
/// how far the page has scrolled, so it leaves with the hero.
fn header_rect(panel: Rect, scrolled: f32) -> Rect {
    Rect::from_min_size(
        panel.min - vec2(0.0, scrolled.max(0.0)),
        vec2(panel.width(), 340.0),
    )
}

/// The shadow the header casts on a page scrolled under it, deepening over
/// the first few points of scrolling. Dark in both themes, lighter over a
/// light page.
fn header_shadow(ui: &egui::Ui, page: Rect, scrolled: f32, dark: bool) {
    let depth = (scrolled / 24.0).clamp(0.0, 1.0);
    if depth <= 0.0 {
        return;
    }
    let strength = if dark { 110.0 } else { 36.0 };
    let rect = Rect::from_min_size(page.min, vec2(page.width(), 14.0));
    widgets::paint_vertical_gradient(
        ui,
        rect,
        egui::Color32::from_black_alpha((strength * depth) as u8),
        egui::Color32::TRANSPARENT,
    );
}

/// Without a native title bar, the top of every panel drags the window, not
/// only the page's top bar.
const fn titlebar_spans_window(on_macos: bool, custom_titlebar: bool) -> bool {
    on_macos || custom_titlebar
}

/// The room the top bar's own controls need beside the caption buttons: the
/// 760-point minimum with a 250-point sidebar leaves 510 points.
const TOPBAR_MIN_CONTENT: f32 = 510.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct WindowControlsReservation {
    pub topbar_width: f32,
    pub topbar_top: f32,
}

/// The caption buttons on the right belong to the top bar, which spans the
/// window: beside its controls, or above them in a window too narrow.
fn controls_reservation(
    footprint: fastframe_titlebar::Footprint,
    topbar_width: f32,
) -> WindowControlsReservation {
    let mut space = WindowControlsReservation {
        topbar_width: 0.0,
        topbar_top: 0.0,
    };
    if footprint.right <= 0.0 {
        return space;
    }
    let reserve = footprint.reserve(topbar_width, TOPBAR_MIN_CONTENT);
    space.topbar_width = reserve.inline_width;
    space.topbar_top = reserve.push_down;
    space
}

/// Left-hand Linux controls sit above the top bar's own.
pub(super) fn linux_left_controls_inset(ctx: &egui::Context) -> f32 {
    if !cfg!(target_os = "linux") {
        return 0.0;
    }
    let footprint = fastframe_titlebar::footprint(ctx, theme::CUSTOM_TOP_BAR_HEIGHT);
    if footprint.left > 0.0 {
        footprint.height
    } else {
        0.0
    }
}

pub(super) fn window_controls_reservation(
    ctx: &egui::Context,
    topbar_width: f32,
) -> WindowControlsReservation {
    controls_reservation(
        fastframe_titlebar::footprint(ctx, theme::CUSTOM_TOP_BAR_HEIGHT),
        topbar_width,
    )
}

/// Draws the caption buttons over the window's top corners in the palette's
/// colours: Windows' glyphs in the secondary text colour, GNOME's round
/// buttons in the text colour on the hover surface.
fn caption_buttons(ui: &mut egui::Ui, palette: &theme::Palette, locale: crate::i18n::Locale) {
    use crate::i18n::gettext;
    let style = fastframe_titlebar::Style {
        icon: if cfg!(target_os = "linux") {
            palette.text
        } else {
            palette.secondary
        },
        button: palette.surface_hover,
        header_height: theme::CUSTOM_TOP_BAR_HEIGHT,
    };
    // Literal calls, so xgettext extracts each label.
    let minimize = gettext(locale, "Minimize");
    let maximize = gettext(locale, "Maximize");
    let restore = gettext(locale, "Restore");
    let close = gettext(locale, "Close");
    let labels = fastframe_titlebar::Labels {
        minimize: &minimize,
        maximize: &maximize,
        restore: &restore,
        close: &close,
    };
    fastframe_titlebar::controls(ui, &style, &labels);
}

pub fn blend(base: Color32, tint: Color32, amount: f32) -> Color32 {
    let a = egui::Rgba::from(base);
    let b = egui::Rgba::from(tint);
    let mixed = a * (1.0 - amount) + b * amount;
    let mut color = Color32::from(mixed);
    color[3] = 255;
    color
}

fn toasts(app: &mut App, ctx: &egui::Context, bottom_offset: f32) {
    if app.toasts.is_empty() {
        return;
    }
    let palette = app.palette;
    // Translators: A button on a notice that a playlist change failed: send it again.
    let retry = crate::i18n::gettext(app.locale, "Retry");
    // Translators: A button that closes a notice.
    let dismiss = crate::i18n::gettext(app.locale, "Dismiss");
    // Only a notice that stays has buttons; the rest let clicks through.
    let interactable = app.toasts.iter().any(Toast::has_buttons);
    // Translators: A button on a notice that takes back the Library change just made.
    let undo = crate::i18n::gettext(app.locale, "Undo");
    let mut actions = Vec::new();
    // A notice whose Undo was pressed goes at once.
    let mut taken = None;
    egui::Area::new(egui::Id::new("toasts"))
        .anchor(Align2::RIGHT_BOTTOM, vec2(-20.0, -bottom_offset))
        .order(egui::Order::Tooltip)
        .interactable(interactable)
        .show(ctx, |ui| {
            ui.spacing_mut().item_spacing.y = 8.0;
            for (index, toast) in app.toasts.iter().enumerate() {
                let age = toast.created.elapsed().as_secs_f32();
                let life = toast.lifetime().as_secs_f32();
                let alpha = if age < 0.15 {
                    age / 0.15
                } else if toast.sticky() {
                    1.0
                } else if age > life - 0.4 {
                    ((life - age) / 0.4).clamp(0.0, 1.0)
                } else {
                    1.0
                };
                ui.set_opacity(alpha);
                Frame::new()
                    .fill(palette.overlay)
                    .stroke(Stroke::new(1.0, palette.outline))
                    .corner_radius(CornerRadius::same(theme::RADIUS))
                    .inner_margin(Margin::symmetric(14, 10))
                    .shadow(egui::epaint::Shadow {
                        offset: [0, 4],
                        blur: 16,
                        spread: 0,
                        color: palette.shadow,
                    })
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            let (icon, color) = match toast.kind {
                                ToastKind::Info => (Icon::CircleCheck, palette.accent),
                                ToastKind::Error => (Icon::CircleAlert, palette.danger),
                            };
                            theme::icon(ui, icon, 16.0, color);
                            // Laid out at its own width. The area
                            // remembers its size, so after a short toast a
                            // label left to wrap at the area's width broke
                            // long messages on every word.
                            let galley = ui.painter().layout(
                                toast.message.clone(),
                                theme::medium(13.5),
                                palette.text,
                                280.0,
                            );
                            ui.add(egui::Label::new(galley));
                        });
                        if let Some(write) = toast.write.filter(|_| toast.sticky()) {
                            ui.add_space(6.0);
                            ui.horizontal(|ui| {
                                ui.add_space(22.0);
                                if toast.retry
                                    && theme::soft_button(ui, &palette, None, &retry, false)
                                        .clicked()
                                {
                                    actions.push(Action::RetryPlaylistChange(write));
                                }
                                if theme::soft_button(ui, &palette, None, &dismiss, false).clicked()
                                {
                                    actions.push(Action::DismissPlaylistChange(write));
                                }
                            });
                        } else if toast.undo {
                            ui.add_space(6.0);
                            ui.horizontal(|ui| {
                                ui.add_space(22.0);
                                if theme::soft_button(ui, &palette, None, &undo, false).clicked() {
                                    actions.push(Action::Undo);
                                }
                            });
                        } else if let Some(take_back) = &toast.take_back {
                            ui.add_space(6.0);
                            ui.horizontal(|ui| {
                                ui.add_space(22.0);
                                if theme::soft_button(ui, &palette, None, &undo, false).clicked() {
                                    actions.push((**take_back).clone());
                                    taken = Some(index);
                                }
                            });
                        }
                    });
            }
        });
    if let Some(index) = taken {
        let _ = app.toasts.remove(index);
    }
    app.actions.extend(actions);
}

#[cfg(test)]
mod window_chrome_tests {
    use super::*;
    use fastframe_titlebar::Footprint;

    /// Windows' three buttons in its 48-point header.
    const BUTTONS: Footprint = Footprint {
        left: 0.0,
        right: 3.0 * 36.0 + 5.0,
        height: theme::CUSTOM_TOP_BAR_HEIGHT,
    };

    #[test]
    fn the_side_panels_drag_a_window_without_a_native_title_bar() {
        assert!(titlebar_spans_window(true, false));
        assert!(titlebar_spans_window(false, true));
        assert!(!titlebar_spans_window(false, false));
    }

    /// The bar spans the window, so the caption buttons are always its.
    #[test]
    fn caption_space_belongs_to_the_top_bar() {
        let values = |footprint| {
            let space = controls_reservation(footprint, f32::INFINITY);
            [space.topbar_width, space.topbar_top]
        };
        assert_eq!(values(BUTTONS), [BUTTONS.right, 0.0]);
        // No buttons on the right: full screen, the native frame, macOS's
        // traffic lights, or a GNOME layout with them all on the left.
        let none = Footprint {
            left: 50.0,
            ..Footprint::default()
        };
        assert_eq!(values(none), [0.0; 2]);
    }

    #[test]
    fn minimum_windows_window_stacks_caption_space_above_the_topbar() {
        let available = 760.0 - 250.0;
        let space = controls_reservation(BUTTONS, available);
        assert_eq!(space.topbar_width, 0.0);
        assert_eq!(space.topbar_top, BUTTONS.height);

        let inline =
            controls_reservation(BUTTONS, TOPBAR_MIN_CONTENT + BUTTONS.right);
        assert_eq!(inline.topbar_width, BUTTONS.right);
        assert_eq!(inline.topbar_top, 0.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The grip's dots sit on pixel middles, evenly spaced in whole pixels,
    /// at every scaling.
    #[test]
    fn the_grip_dots_are_even_on_whole_pixels() {
        for ppp in [1.0, 1.25, 1.5, 1.75, 2.0, 2.5, 3.0] {
            for centre in [egui::pos2(100.0, 20.0), egui::pos2(333.37, 41.9)] {
                let dots: Vec<egui::Pos2> = super::grip_dots(centre, ppp)
                    .iter()
                    .map(|dot| egui::pos2(dot.x * ppp, dot.y * ppp))
                    .collect();
                for dot in &dots {
                    for value in [dot.x, dot.y] {
                        assert!(((value - 0.5) - (value - 0.5).round()).abs() < 1e-3, "{dot:?} at {ppp}");
                    }
                }
                let across = [dots[1].x - dots[0].x, dots[2].x - dots[1].x];
                assert!((across[0] - across[1]).abs() < 1e-3, "{across:?} at {ppp}");
                assert!((dots[3].x - dots[0].x).abs() < 1e-3);
                assert!(dots[3].y > dots[0].y);
                assert!((dots[4].y - dots[3].y).abs() < 1e-3);
            }
        }
    }

    /// A page fades from its cover's colour while art tints the interface,
    /// otherwise from the palette's own wash, and from nothing when the
    /// palette has none.
    #[test]
    fn the_header_fades_from_the_art_or_the_palettes_wash() {
        let mut palette = theme::Palette::dark();
        assert_eq!(header_wash(&palette, false, None), None);

        let art = Color32::from_rgb(0x50, 0x38, 0xc8);
        let (page, _) = header_wash(&palette, false, Some(art)).unwrap();
        let (overview, _) = header_wash(&palette, true, Some(art)).unwrap();
        assert_eq!(page, blend(palette.window, art, 0.85));
        assert_eq!(overview, blend(palette.window, art, 0.45));

        palette.tint = Color32::from_black_alpha(24);
        assert_eq!(
            header_wash(&palette, false, None),
            Some((palette.tint, Color32::TRANSPARENT))
        );
        assert_eq!(
            header_wash(&palette, false, Some(art)).unwrap().0,
            page,
            "art wins over the wash"
        );
    }

    /// The wash sits at the top of an unscrolled page and leaves with the
    /// hero as the page scrolls, instead of staying behind the page.
    #[test]
    fn the_header_wash_scrolls_away_with_the_page() {
        let panel = Rect::from_min_size(egui::pos2(0.0, 80.0), vec2(800.0, 600.0));
        assert_eq!(header_rect(panel, 0.0).min, panel.min);
        assert_eq!(header_rect(panel, 0.0).width(), 800.0);
        assert_eq!(header_rect(panel, 120.0).min.y, panel.min.y - 120.0);
        assert_eq!(header_rect(panel, 120.0).max.y, panel.min.y + 220.0);
        assert!(
            header_rect(panel, 400.0).max.y < panel.min.y,
            "gone once scrolled past"
        );
        assert_eq!(
            header_rect(panel, -5.0).min,
            panel.min,
            "no overscroll bounce"
        );
    }

    /// The header casts a shadow only on a page scrolled under it, and it
    /// is black in both themes, never the page's own colour.
    #[test]
    fn the_header_shadow_appears_once_the_page_scrolls() {
        let ctx = egui::Context::default();
        let page = Rect::from_min_size(egui::pos2(0.0, 80.0), vec2(800.0, 600.0));
        let shadows = |scrolled: f32, dark: bool| {
            let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
                header_shadow(ui, page, scrolled, dark);
            });
            output.textures_delta.clear();
            output
                .shapes
                .iter()
                .filter_map(|shape| match &shape.shape {
                    egui::Shape::Mesh(mesh) => Some(mesh.vertices.clone()),
                    _ => None,
                })
                .flatten()
                .collect::<Vec<_>>()
        };
        assert!(
            shadows(0.0, true).is_empty(),
            "nothing at the top of the page"
        );
        for dark in [true, false] {
            let vertices = shadows(40.0, dark);
            let top = vertices
                .iter()
                .find(|vertex| vertex.pos.y == page.top())
                .expect("a shadow along the page's top edge");
            assert!(top.color.a() > 0);
            assert_eq!((top.color.r(), top.color.g(), top.color.b()), (0, 0, 0));
        }
    }
}

#[cfg(test)]
mod side_panel_landing_tests {
    use super::*;

    /// A dragged panel lands at the edge on the pointer's half, before the
    /// panels there that are nearer the window's edge than the pointer is
    /// counted, and the line stands where it would.
    #[test]
    fn a_dragged_panel_lands_on_the_pointers_side_and_place() {
        let window = Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1200.0, 800.0));
        let page = Rect::from_min_max(egui::pos2(300.0, 0.0), egui::pos2(700.0, 800.0));
        let queue = PanelPlace {
            panel: SidePanel::Queue,
            edge: PanelEdge::Right,
        };
        let friends = PanelPlace {
            panel: SidePanel::Friends,
            edge: PanelEdge::Right,
        };
        let outer = Rect::from_min_max(egui::pos2(950.0, 0.0), egui::pos2(1200.0, 800.0));
        let inner = Rect::from_min_max(egui::pos2(700.0, 0.0), egui::pos2(950.0, 800.0));
        let others = [(queue, outer), (friends, inner)];
        assert_eq!(
            panel_landing(1100.0, window, page, &others),
            (PanelEdge::Right, 0, 1200.0),
            "over the outer panel's middle: nearest the edge"
        );
        assert_eq!(
            panel_landing(900.0, window, page, &others),
            (PanelEdge::Right, 1, 950.0),
            "between the two"
        );
        assert_eq!(
            panel_landing(650.0, window, page, &others),
            (PanelEdge::Right, 2, 700.0),
            "inside them both, beside the page"
        );
        assert_eq!(
            panel_landing(100.0, window, page, &others),
            (PanelEdge::Left, 0, 300.0),
            "the left half, beside the page, with none there"
        );
    }

    /// The page dragged over the panels passes those whose middles the
    /// pointer is beyond, the nearest first.
    #[test]
    fn a_dragged_page_passes_the_panels_the_pointer_is_beyond() {
        let span =
            |from: f32, to: f32| Rect::from_min_max(egui::pos2(from, 0.0), egui::pos2(to, 800.0));
        let at = |panel, edge| PanelPlace { panel, edge };
        let page = span(300.0, 700.0);
        let open = [
            (at(SidePanel::Library, PanelEdge::Left), span(0.0, 300.0)),
            (at(SidePanel::Queue, PanelEdge::Right), span(950.0, 1200.0)),
            (at(SidePanel::Friends, PanelEdge::Right), span(700.0, 950.0)),
        ];
        for x in [200.0, 310.0, 600.0, 800.0] {
            assert_eq!(
                page_landing(x, page, &open).0,
                [],
                "{x}: no panel's middle passed"
            );
            assert_eq!(page_landing(x, page, &open).2, 300.0);
        }
        assert_eq!(
            page_landing(100.0, page, &open),
            (vec![SidePanel::Library], PanelEdge::Right, 0.0)
        );
        assert_eq!(
            page_landing(900.0, page, &open),
            (vec![SidePanel::Friends], PanelEdge::Left, 950.0)
        );
        assert_eq!(
            page_landing(1150.0, page, &open),
            (
                vec![SidePanel::Friends, SidePanel::Queue],
                PanelEdge::Left,
                1200.0
            )
        );
    }
}
