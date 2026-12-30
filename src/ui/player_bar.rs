//! The now-playing bar along the bottom of the window.

use egui::{Align, Color32, FontId, Frame, Layout, Margin, Rect, Sense, Stroke, UiBuilder, Vec2, pos2, vec2};

use crate::app::{App, NowPlaying};
use crate::i18n::{gettext, ngettext, pgettext};
use crate::model::{Action, DragTrack, Page};
use crate::player::RepeatMode;
use crate::theme::{self, Icon};
use crate::util;

use super::widgets::{PlaylistChecks, SliderEvent, thin_slider, thin_slider_in, wave_slider};

mod arrange;

pub(crate) use arrange::{
    arranging, parts_checklist, reset as reset_arrangement, reset_label, set_arranging, snap_label, song_lines_checklist,
};

/// How much of the playing art's tint the bar's fill carries.
const TINT_STRENGTH: f32 = 0.12;
/// How long the bar takes to cross over to a new song's tint.
const TINT_FADE_SECONDS: f32 = 0.45;
const TINT_SESSION_ID: &str = "player-bar-tint-session";
/// The playlist checklist a liked song's heart opens.
const LIKED_POPUP_ID: &str = "player-bar-liked-playlists";
/// The add button's checklist, apart from the heart's.
const ADD_POPUP_ID: &str = "player-bar-add-to-playlists";
/// How strongly the visualizer shows through behind the controls: the
/// spectrum's bars fade from their foot to their top, with a glow around
/// them and a brighter cap above. Nothing flashes the whole bar: a bar's
/// light is where it reaches, so the bar is no brighter or darker as a whole
/// than its bands are.
const SPECTRUM_ALPHA: (f32, f32) = (0.28, 0.08);
const GLOW_ALPHA: f32 = 0.12;
const PEAK_ALPHA: f32 = 0.7;
/// The peak cap's thickness, and its gap above the band.
const PEAK_HEIGHT: f32 = 2.0;
const PEAK_GAP: f32 = 2.0;
/// The waveform's line, as layers from the widest glow to the core, the
/// shading under it, and its mirrored echo.
const WAVE_LAYERS: [(f32, f32); 3] = [(9.0, 0.06), (4.0, 0.16), (1.6, 0.85)];
const WAVE_FILL_ALPHA: f32 = 0.14;
const WAVE_ECHO_ALPHA: f32 = 0.18;
/// With the visualizer fading around the seek bar: how far past the seek
/// bar it is gone entirely, and over how much more it comes back, across
/// and up and down.
const FADE_CLEAR: Vec2 = vec2(24.0, 10.0);
const FADE_RAMP: Vec2 = vec2(40.0, 24.0);
/// How much more strongly the visualizer paints over a light bar.
const LIGHT_STRENGTH: f32 = 1.5;
/// The gap between spectrum bars.
const SPECTRUM_GAP: f32 = 2.0;

/// Forget this bar's animation session while the sign-in screen is shown.
pub(crate) fn end_tint_session(ctx: &egui::Context) {
    ctx.data_mut(|data| data.remove::<u64>(egui::Id::new(TINT_SESSION_ID)));
}

/// Under this many points across, the bar is a phone's: the song and its
/// buttons in one row, the transport under them. The main window's least
/// width keeps a computer's bar above it.
const STACKED_BELOW: f32 = 600.0;
/// What the stacked bar adds for its top row.
const STACKED_ROW: f32 = 52.0;
/// The song's least room in the stacked bar: the cover and some title.
const SONG_LEAST: f32 = 56.0 + 12.0 + 120.0;

/// Whether a window `width` points across stacks the bar.
pub(super) fn stacked(width: f32) -> bool {
    width < STACKED_BELOW
}

/// Whether the bar drew the sleep timer's moon this pass: a stacked bar
/// beside its mute tile, a computer's under it (round 183). The bar is
/// drawn before the top bar, which shows the moon when the bar didn't, as
/// with the mute tile hidden: so the moon is there once on every frame,
/// even the one where the mute tile is ticked or unticked while arranging.
pub(super) fn moon_drawn(ctx: &egui::Context) -> bool {
    ctx.data(|data| data.get_temp::<u64>(egui::Id::new(MOON_DRAWN)))
        == Some(ctx.cumulative_pass_nr())
}

/// The pass in which the bar last drew the moon.
const MOON_DRAWN: &str = "player-bar-moon-drawn";

/// Notes that the bar drew the moon this pass, see [`moon_drawn`].
fn mark_moon(ctx: &egui::Context) {
    let pass = ctx.cumulative_pass_nr();
    ctx.data_mut(|data| data.insert_temp(egui::Id::new(MOON_DRAWN), pass));
}

/// Whether a computer's bar stands the moon under its mute tile: not a
/// phone's, which keeps the bar it had, landscape and on a tablet too.
pub(super) fn moon_under_mute() -> bool {
    !super::phone::panes::enabled()
}

/// The bar's height in a window `size` points across and tall, with
/// `chosen` the height dragged to: kept to the least and most, and to a
/// third of the window. A phone's bar keeps the height it always had, with
/// its top row on it.
pub fn height_for(chosen: f32, size: Vec2) -> f32 {
    if stacked(size.x) {
        return theme::PLAYER_BAR_HEIGHT + STACKED_ROW;
    }
    let (_, range) = crate::settings::PLAYER_BAR_HEIGHTS;
    chosen
        .clamp(*range.start(), *range.end())
        .min((size.y / 3.0).max(*range.start()))
}

/// The bar's height in `app`'s main window.
pub fn height(app: &App, ctx: &egui::Context) -> f32 {
    height_for(app.settings.player_bar_height, ctx.content_rect().size())
}

/// What the bar's grip at its top edge is: a band this tall across it.
const GRIP_HEIGHT: f32 = 8.0;

/// The grip along the bar's top edge, `rect` its outline: a drag sets the
/// bar's height, a double click puts it back. It draws nothing; the cursor
/// shows it.
fn grip(app: &mut App, ui: &egui::Ui, rect: Rect) {
    let band = Rect::from_min_max(
        pos2(rect.left(), rect.top() - GRIP_HEIGHT / 2.0),
        pos2(rect.right(), rect.top() + GRIP_HEIGHT / 2.0),
    );
    let response = ui
        .interact(
            band,
            egui::Id::new("player-bar-grip"),
            Sense::click_and_drag(),
        )
        .on_hover_cursor(egui::CursorIcon::ResizeVertical);
    let tip = gettext(app.locale, "Drag to change the player bar's height");
    response
        .widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Other, ui.is_enabled(), &tip));
    // No mark is drawn: the cursor says the edge resizes the bar.
    if response.dragged() {
        let size = ui.ctx().content_rect().size();
        let now = height_for(app.settings.player_bar_height, size);
        app.settings.player_bar_height = height_for(now - response.drag_delta().y, size);
    }
    if response.drag_stopped() {
        app.actions.push(Action::SettingsChanged);
    }
    if response.double_clicked() {
        app.settings.player_bar_height = crate::settings::PLAYER_BAR_HEIGHTS.0;
        app.actions.push(Action::SettingsChanged);
    }
}

/// The bar. In song colours, the cover's colour stands in for the theme's
/// accent for as long as the bar draws, so its tiles, waveform, volume and
/// menus all take it.
pub fn show(app: &mut App, ui: &mut egui::Ui) {
    let theme = app.palette;
    let fill = eased_fill(ui.ctx(), theme.panel, app.now_playing_tint());
    let song = app
        .settings
        .song_colours
        .then(|| app.song_art_palette())
        .flatten()
        .and_then(|art| song_palette(theme, art, fill));
    if let Some(song) = song {
        app.palette = song;
        show_bar(app, ui, fill);
        app.palette = theme;
    } else {
        show_bar(app, ui, fill);
    }
}

/// The bar's fill and, in song colours, the palette it draws in, for what
/// stands in for the bar, such as the phone's Now Playing sheet.
pub(super) fn colours(app: &App, ctx: &egui::Context) -> (Color32, Option<theme::Palette>) {
    let theme = app.palette;
    let fill = eased_fill(ctx, theme.panel, app.now_playing_tint());
    let song = app
        .settings
        .song_colours
        .then(|| app.song_art_palette())
        .flatten()
        .and_then(|art| song_palette(theme, art, fill));
    (fill, song)
}

/// How strongly the song's colour must stand out from the bar behind it:
/// the contrast asked of controls and large text.
const SONG_CONTRAST: f32 = 3.0;

/// The theme with the cover's colour as its accent: the heaviest of the
/// cover's colours that has a hue, lightened over a dark bar or deepened
/// over a light one until it stands out from `fill`. A cover of greys
/// leaves the theme as it is.
fn song_palette(
    theme: crate::theme::Palette,
    art: &[[u8; 3]],
    fill: Color32,
) -> Option<crate::theme::Palette> {
    let &[r, g, b] = art.iter().find(|&&rgb| crate::images::has_hue(rgb))?;
    let lighter = luminance(fill) < 0.18;
    let accent = readable_on(
        within_brightness(Color32::from_rgb(r, g, b), theme.dark),
        fill,
        lighter,
    );
    let toward = if lighter {
        Color32::WHITE
    } else {
        Color32::BLACK
    };
    let on_accent = if contrast(Color32::BLACK, accent) >= contrast(Color32::WHITE, accent) {
        Color32::BLACK
    } else {
        Color32::WHITE
    };
    Some(crate::theme::Palette {
        accent,
        accent_hover: accent.lerp_to_gamma(toward, 0.15),
        on_accent,
        ..theme
    })
}

/// `colour`, lighter (`lighter`) or deeper in small steps until it stands
/// out from `fill` by [`SONG_CONTRAST`]. Lightening ends at white and
/// deepening at black, so it always ends.
fn readable_on(colour: Color32, fill: Color32, lighter: bool) -> Color32 {
    let mut hsva = egui::ecolor::Hsva::from(colour);
    hsva.a = 1.0;
    loop {
        let drawn = Color32::from(hsva);
        let done = if lighter {
            hsva.v >= 1.0 && hsva.s <= 0.0
        } else {
            hsva.v <= 0.0
        };
        if done || contrast(drawn, fill) >= SONG_CONTRAST {
            return drawn;
        }
        if !lighter {
            hsva.v = (hsva.v - 0.04).max(0.0);
        } else if hsva.v < 1.0 {
            hsva.v = (hsva.v + 0.04).min(1.0);
        } else {
            hsva.s = (hsva.s - 0.04).max(0.0);
        }
    }
}

/// Relative luminance, 0 for black to 1 for white.
fn luminance(colour: Color32) -> f32 {
    let linear = egui::Rgba::from(colour);
    0.2126 * linear.r() + 0.7152 * linear.g() + 0.0722 * linear.b()
}

/// How far apart two colours stand, from 1 (the same) to 21 (black and
/// white), as WCAG measures it.
fn contrast(a: Color32, b: Color32) -> f32 {
    let (a, b) = (luminance(a), luminance(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

fn show_bar(app: &mut App, ui: &mut egui::Ui, fill: Color32) {
    let palette = app.palette;
    let window_width = ui.ctx().content_rect().width();
    egui::Panel::bottom("player-bar")
        .exact_size(height(app, ui.ctx()))
        .resizable(false)
        .show_separator_line(false)
        .frame(
            Frame::new()
                .fill(fill)
                .inner_margin(Margin::symmetric(16, 0)),
        )
        .show(ui, |ui| {
            let rect = ui.max_rect();
            let now = app.now_playing_shown();
            // The whole bar, margins included, behind everything else.
            let behind = rect.expand2(vec2(16.0, 0.0));
            let glowing = glow(app, ui, behind, now.as_ref(), stacked(window_width));
            let vis = visualizer(app, ui, behind, now.as_ref());
            if vis.moving {
                let mut rate = app.visualiser_fps();
                if app.strip_levels.is_some() {
                    let focused = ui
                        .ctx()
                        .input(|input| input.viewport().focused != Some(false));
                    rate = strip_fps(rate, focused);
                }
                theme::visualiser_frame(ui.ctx(), rate);
            }
            // Room just over the visualizer, under the controls, for the soft
            // boxes behind them. They come before the veil, but either order
            // looks the same: both are the bar's own colour, and one colour
            // laid over itself comes out alike in either order.
            let boxes = ui.painter().add(egui::Shape::Noop);
            // Room just over the visualizer, under everything else, for
            // the seek bar to fade it out around itself.
            let veil = (ui.painter().add(egui::Shape::Noop), fill);
            // Arrange mode is a computer's: a phone's bar keeps its own.
            if stacked(window_width) && arrange::arranging(ui.ctx()) {
                arrange::set_arranging(ui.ctx(), false);
            }
            let arranging = arrange::arranging(ui.ctx());
            // Its empty space is the visualizer's control, as Winamp's
            // visualizer was: a click moves to the next mode. The controls
            // drawn after it take their own clicks.
            if app.settings.player_bar_vis_click && app.visualizers_available() && !arranging {
                let empty = ui.interact(
                    behind,
                    ui.id().with("player-bar-visualizer"),
                    Sense::click(),
                );
                // An open tooltip stays while the pointer is inside its widget's
                // rect, and this one spans the bar: offer it only while the empty
                // space itself is hovered, not the controls over it.
                let empty = if empty.hovered() {
                    empty.on_hover_text_at_pointer(if cfg!(target_os = "android") {
                        gettext(app.locale, "Tap to change the visualizer")
                    } else {
                        gettext(app.locale, "Click to change the visualizer")
                    })
                } else {
                    empty
                };
                if empty.clicked() {
                    app.actions.push(Action::CyclePlayerBarVis);
                }
            }
            ui.painter().hline(
                rect.x_range(),
                rect.top() + 0.5,
                egui::Stroke::new(1.0, palette.outline),
            );
            if stacked(window_width) {
                set_painted_boxes(ui.ctx(), Vec::new());
                show_stacked(app, ui, rect, now.as_ref(), veil);
                return;
            }
            let slots = arrange::slots(&app.settings);
            let arranged = arrange::Arranged::of(rect, &slots, app.settings.volume_box);
            let drawn = if arranging {
                // The parts are shown as they are, but rest: nothing they
                // would do from a press or a drag reaches the player.
                // A seek or volume held as arranging began is let go, not
                // left showing a place it will never be set to.
                let actions = app.actions.len();
                forget_previews(app, ui.ctx());
                let mut resting = ui.new_child(UiBuilder::new().max_rect(ui.max_rect()));
                resting.disable();
                let drawn = draw_parts(app, &mut resting, now.as_ref(), &arranged, rect, veil);
                app.actions.truncate(actions);
                forget_previews(app, ui.ctx());
                arrange::overlay(app, ui, &arranged, rect, &slots);
                arrange::panel(app, ui.ctx(), behind);
                drawn
            } else {
                grip(app, ui, behind);
                draw_parts(app, ui, now.as_ref(), &arranged, rect, veil)
            };
            // A checklist stays open only from a part that shows.
            if !arranged.has(crate::settings::BarItem::Add) {
                close_checklist(ui, ADD_POPUP_ID);
            }
            if !arranged.has(crate::settings::BarItem::Heart) {
                close_checklist(ui, LIKED_POPUP_ID);
            }
            // Only while the visualizer paints behind the controls: at rest,
            // or with it off, the boxes would be the bar's colour on itself.
            let mut groups = Vec::new();
            if vis.painted && app.settings.player_bar_boxes {
                groups = drawn;
                groups.sort_by_key(|(group, _)| *group as u8);
            }
            groups.retain(|(_, used)| used.is_positive());
            let painted = box_rects(&groups);
            if !painted.is_empty() {
                let mut mesh = egui::Mesh::default();
                for (_, solid, reach) in &painted {
                    mesh.append(soft_box(*solid, *reach, fill));
                }
                ui.painter()
                    .with_clip_rect(behind)
                    .set(boxes, egui::Shape::mesh(mesh));
            }
            set_painted_boxes(ui.ctx(), painted);
            if glowing {
                idle_stage(app, ui, behind, fill);
            }
        });
}

/// Draws a computer's bar's parts as `arranged` in `ui`, `rect` the bar's
/// inside: the song's, the play buttons, the seek bar and the volume, in
/// that order, as before round 179. Gives back what each drew over, with
/// its group, for the boxes behind them; the seek bar's only while the veil
/// doesn't hide the visualizer around it already.
fn draw_parts(
    app: &mut App,
    ui: &mut egui::Ui,
    now: Option<&NowPlaying>,
    arranged: &arrange::Arranged,
    rect: Rect,
    veil: (egui::layers::ShapeIdx, Color32),
) -> Vec<(Group, Rect)> {
    use arrange::RunKind;
    let mut drawn = Vec::new();
    // What the song's words drew to, when the song stands just left of the
    // seek bar in the row: a seek bar at the left starts past them.
    let mut words_right = None;
    for run in draw_order(arranged) {
        match run.kind {
            RunKind::Song => {
                let used = now_playing_block(
                    app,
                    ui,
                    run.rect,
                    now,
                    arranged.compact_for(run),
                    arranged.look(run),
                );
                if song_left_of_seek(arranged, run) && used.is_positive() {
                    words_right = Some(used.right());
                }
                drawn.push((Group::Song, used));
            }
            RunKind::Transport => {
                let used = transport_buttons(app, ui, now, run.rect.center(), 1.0);
                drawn.push((Group::Transport, used));
            }
            RunKind::Seek => {
                let (progress, grab) = arranged.seek_rooms(run);
                let pointer = ui.input(|input| input.pointer.latest_pos());
                let room = SeekRoom {
                    grab,
                    narrow: app.settings.waveform_seek && !app.settings.waveform_full_width,
                    place: app.settings.waveform_place,
                    bar: rect,
                    yields: !seek_held(ui.ctx()) && seek_yields(arranged, run, pointer),
                    after: words_right.map(|right| (right + GROUP_GAP, 0.0)),
                };
                let seek = progress_in(
                    app,
                    ui,
                    now,
                    progress,
                    arranged.compact_for(run),
                    veil,
                    Some(room),
                );
                // The veil is already whole over the seek bar.
                if !seek.veiled {
                    drawn.push((Group::Seek, seek.used));
                }
            }
            RunKind::Volume => {
                let mut volume_ui = ui.new_child(
                    UiBuilder::new()
                        .max_rect(run.rect)
                        .layout(Layout::right_to_left(Align::Center)),
                );
                desktop_volume(app, &mut volume_ui, now, &run.items);
                drawn.push((Group::Extras, volume_ui.min_rect()));
            }
        }
    }
    drawn
}

/// Whether `song` stands in `arranged`'s row just left of the seek bar,
/// with the words its last piece.
fn song_left_of_seek(arranged: &arrange::Arranged, song: &arrange::Run) -> bool {
    use arrange::RunKind;
    let row = arranged
        .runs
        .iter()
        .filter(|run| !run.free)
        .collect::<Vec<_>>();
    !song.free
        && song.items.last() == Some(&crate::settings::BarItem::Words)
        && row.windows(2).any(|pair| {
            std::ptr::eq(pair[0], song) && pair[1].kind == RunKind::Seek
        })
}

/// The order `draw_parts` draws `arranged`'s runs in: the row's song, play
/// buttons, seek bar and volume, as before round 179, then those dropped
/// where they are in the same order, over the row and after it, so a free
/// part laid over another takes its own presses.
fn draw_order(arranged: &arrange::Arranged) -> Vec<&arrange::Run> {
    use arrange::RunKind;
    let mut order = Vec::with_capacity(arranged.runs.len());
    for free in [false, true] {
        for kind in [
            RunKind::Song,
            RunKind::Transport,
            RunKind::Seek,
            RunKind::Volume,
        ] {
            order.extend(
                arranged
                    .runs
                    .iter()
                    .filter(|run| run.free == free && run.kind == kind),
            );
        }
    }
    order
}

/// Whether the seek bar `seek` takes no press with the pointer `at`: over
/// a part dropped where it is, or, the seek bar itself dropped, over any
/// other part, its reach above, below and past its ends gives way to that
/// part.
fn seek_yields(arranged: &arrange::Arranged, seek: &arrange::Run, at: Option<egui::Pos2>) -> bool {
    let Some(at) = at else {
        return false;
    };
    arranged.runs.iter().any(|run| {
        run.kind != arrange::RunKind::Seek && (run.free || seek.free) && run.rect.contains(at)
    })
}

/// Whether the seek bar is being pressed or dragged: it keeps the pointer
/// then, wherever it goes.
fn seek_held(ctx: &egui::Context) -> bool {
    let id = egui::Id::new(SEEK_SLIDER_ID);
    ctx.dragged_id() == Some(id) || ctx.data(|data| data.get_temp::<f32>(id)).is_some()
}

/// The seek bar's and the volume's id.
const SEEK_SLIDER_ID: &str = "seek-slider";
const VOLUME_SLIDER_ID: &str = "volume-slider";

/// Lets go of a seek or volume being held: what they show, and where their
/// sliders were dragged to.
fn forget_previews(app: &mut App, ctx: &egui::Context) {
    app.seek_preview = None;
    app.volume_preview = None;
    ctx.data_mut(|data| {
        data.remove::<f32>(egui::Id::new(SEEK_SLIDER_ID));
        data.remove::<f32>(egui::Id::new(VOLUME_SLIDER_ID));
        // The triangle's own: the volume and the place it was taken from.
        data.remove::<(f32, f32)>(egui::Id::new(VOLUME_SLIDER_ID).with("from"));
    });
}

/// A phone's bar: the song on the left of the top row and the buttons to
/// its right, the transport and progress under them, as wide as the bar.
fn show_stacked(
    app: &mut App,
    ui: &mut egui::Ui,
    rect: Rect,
    now: Option<&NowPlaying>,
    veil: (egui::layers::ShapeIdx, Color32),
) {
    let top = Rect::from_min_max(
        rect.min,
        pos2(rect.right(), rect.top() + STACKED_ROW + 12.0),
    );
    let right_band = Rect::from_min_max(
        pos2(rect.left(), top.center().y - 15.0),
        pos2(rect.right(), top.center().y + 15.0),
    );
    let mut right_ui = ui.new_child(
        UiBuilder::new()
            .max_rect(right_band)
            .layout(Layout::right_to_left(Align::Center)),
    );
    extras(app, &mut right_ui, now, rect.left() + SONG_LEAST);
    let song = Rect::from_min_max(
        top.min,
        pos2(right_ui.min_rect().left() - TRANSPORT_GAP, top.bottom()),
    );
    now_playing_block(app, ui, song, now, false, SongLook::stacked());
    let bottom = Rect::from_min_max(
        pos2(rect.left(), rect.bottom() - theme::PLAYER_BAR_HEIGHT),
        rect.max,
    );
    transport_buttons(app, ui, now, pos2(bottom.center().x, bottom.top() + 26.0), 1.0);
    let row = Rect::from_min_max(
        pos2(bottom.left(), bottom.top() + 50.0),
        pos2(bottom.right(), bottom.bottom() - 6.0),
    );
    progress(app, ui, now, row, false, veil);
}

/// How far the horizon glow rises above the bar at most, and at rest while
/// a song sounds, in points.
const HORIZON_REACH: f32 = 40.0;
const HORIZON_REST: f32 = 4.0;
/// How strong the glow is at the bar's edge, and a third of the way up.
const HORIZON_ALPHA: (f32, f32) = (0.55, 0.24);
/// How far apart the glow's columns stand, in points.
const HORIZON_STEP: f32 = 3.0;
/// How long the glow takes to come and to go, in seconds.
const GLOW_FADE: f32 = 0.3;
/// How long the pointer must be still before the idle stage comes up, and
/// how long it takes to come up, in seconds.
const STAGE_AFTER: f64 = 3.0;
const STAGE_RISE: f32 = 0.6;
/// How much the idle stage dims the controls, and how strong its bars are.
const STAGE_DIM: f32 = 0.8;
const STAGE_ALPHA: f32 = 0.8;
/// The idle stage's bars: how far apart, how wide, and how much of the
/// bar's height they reach.
const STAGE_PITCH: f32 = 10.0;
const STAGE_WIDTH: f32 = 6.0;
const STAGE_REACH: f32 = 0.7;

/// Whether the horizon glow and the idle stage may draw this frame: one of
/// them is chosen, the visualizers can hear the sound, the window is drawn
/// at all (`rate`), and it is in front. While a game or any other window
/// is in front they draw nothing and ask for no frames.
pub(crate) fn glow_allowed(horizon: bool, stage: bool, available: bool, rate: Option<u32>, focused: bool) -> bool {
    (horizon || stage) && available && rate.is_some() && focused
}

/// `shown` a step of `elapsed` seconds on towards `target`, taking `time`
/// seconds for the whole way.
pub(crate) fn ease(shown: f32, target: f32, elapsed: f32, time: f32) -> f32 {
    let step = (elapsed.max(0.0) / time.max(1e-3)).min(1.0);
    if target > shown {
        (shown + step).min(target)
    } else {
        (shown - step).max(target)
    }
}

/// Where the idle stage is after `elapsed` seconds: up over
/// [`STAGE_RISE`] once the pointer has been still for [`STAGE_AFTER`] while
/// a song sounds, and gone at once otherwise, so the controls come straight
/// back the moment the pointer moves.
pub(crate) fn stage_step(shown: f32, still_for: f64, sounding: bool, elapsed: f32) -> f32 {
    if sounding && still_for >= STAGE_AFTER {
        ease(shown, 1.0, elapsed, STAGE_RISE)
    } else {
        0.0
    }
}

/// The level at `across` (0 at the bar's middle, 1 at either end), between
/// the bands: the bass in the middle, the treble out towards the ends.
pub(crate) fn mirrored_level(levels: &[f32], across: f32) -> f32 {
    let Some(last) = levels.len().checked_sub(1) else {
        return 0.0;
    };
    let at = across.clamp(0.0, 1.0) * last as f32;
    let low = at.floor() as usize;
    let high = (low + 1).min(last);
    let share = at - low as f32;
    levels[low] * (1.0 - share) + levels[high] * share
}

/// Steps the spectrum the horizon glow and the idle stage share, and draws
/// the glow along the bar's top edge, in a layer of its own over the page
/// above and under every window and menu. Returns whether they are drawing: the idle stage draws after the
/// controls, only then. Asks for frames only while something moves.
fn glow(app: &mut App, ui: &egui::Ui, bar: Rect, now: Option<&NowPlaying>, stacked: bool) -> bool {
    let ctx = ui.ctx().clone();
    let rate = app.visualiser_fps();
    let focused = ctx.input(|input| input.viewport().focused != Some(false));
    let horizon = app.settings.horizon_glow;
    // A phone has no pointer to keep still, and its bar no room to spare.
    let stage = app.settings.idle_stage && !stacked && !cfg!(target_os = "android");
    if !glow_allowed(horizon, stage, app.visualizers_available(), rate, focused) {
        app.glow_levels = None;
        app.glow_last = None;
        app.glow_presence = 0.0;
        app.stage_shown = 0.0;
        app.glow_analyser = crate::vis::WideAnalyser::default();
        return false;
    }
    let sounding = app.visualizer_sounding(now);
    let instant = std::time::Instant::now();
    let elapsed = app
        .glow_last
        .map_or(1.0 / 60.0, |last| instant.saturating_duration_since(last).as_secs_f32())
        .min(0.25);
    let presence = ease(app.glow_presence, if sounding { 1.0 } else { 0.0 }, elapsed, GLOW_FADE);
    let resting = !sounding && presence == 0.0 && app.glow_analyser.settled();
    if resting {
        app.glow_levels = None;
        app.glow_last = None;
        app.glow_presence = 0.0;
        app.stage_shown = 0.0;
        return false;
    }
    app.glow_last = Some(instant);
    app.glow_presence = presence;
    let samples = if sounding {
        app.winamp
            .tap
            .window(crate::vis::WIDE_SAMPLES, app.visualizer_lag())
    } else {
        Vec::new()
    };
    let raw = app.glow_analyser.step(&samples, instant);
    let levels = app.glow_gain.step(&raw, elapsed);
    // The stage: how long since the pointer moved or a key, click or wheel
    // came.
    let (time, moved_ago, input) = ctx.input(|input| {
        let came = input.events.iter().any(|event| {
            matches!(
                event,
                egui::Event::Key { .. }
                    | egui::Event::Text(_)
                    | egui::Event::PointerButton { .. }
                    | egui::Event::MouseWheel { .. }
                    | egui::Event::Touch { .. }
            )
        });
        (input.time, f64::from(input.pointer.time_since_last_movement()), came)
    });
    if input {
        app.stage_input_at = time;
    }
    let still_for = moved_ago.min(time - app.stage_input_at);
    app.stage_shown = if stage {
        stage_step(app.stage_shown, still_for, sounding, elapsed)
    } else {
        0.0
    };
    if stage && sounding && app.stage_shown == 0.0 && still_for < STAGE_AFTER {
        // One frame when the pointer will have been still long enough.
        ctx.request_repaint_after(std::time::Duration::from_secs_f64(
            (STAGE_AFTER - still_for).max(0.0) + 0.01,
        ));
    }
    if horizon {
        let dark = ui.visuals().dark_mode;
        let colours = vis_colours(app.now_playing_palette(), app.palette.accent, dark);
        let strength = if dark { 1.0 } else { LIGHT_STRENGTH };
        // Its own layer, drawn straight after the panels' and before every
        // window or menu, so it lies over the page above the bar and under
        // anything floating.
        let layer = egui::LayerId::new(egui::Order::Background, egui::Id::new("horizon-glow"));
        ctx.set_sublayer(egui::LayerId::background(), layer);
        let painter = ctx.layer_painter(layer);
        horizon_glow(&painter, bar, &levels, &colours, strength * presence);
    }
    app.glow_levels = Some(levels);
    theme::visualiser_frame(&ctx, rate);
    true
}

/// The horizon glow: columns of light rising from the bar's top edge into
/// the page, as high as the music at that point reaches and fading out on
/// the way up, the bass in the middle and the treble out towards the ends,
/// with the edge itself brightening on the bass.
fn horizon_glow(painter: &egui::Painter, bar: Rect, levels: &[f32], colours: &[Color32], strength: f32) {
    if strength <= 0.0 || bar.width() <= 0.0 {
        return;
    }
    let seam = bar.top();
    let painter = painter.with_clip_rect(Rect::from_min_max(
        pos2(bar.left(), seam - HORIZON_REACH - 1.0),
        pos2(bar.right(), seam + 1.0),
    ));
    let middle = bar.center().x;
    let half = bar.width() / 2.0;
    let columns = (bar.width() / HORIZON_STEP).ceil().max(1.0) as usize;
    let mut mesh = egui::Mesh::default();
    let strong = |colour: Color32, alpha: f32| colour.gamma_multiply((alpha * strength).clamp(0.0, 1.0));
    for column in 0..=columns {
        let x = (bar.left() + column as f32 * HORIZON_STEP).min(bar.right());
        let across = ((x - middle).abs() / half).clamp(0.0, 1.0);
        let level = mirrored_level(levels, across);
        let height = HORIZON_REST + level.clamp(0.0, 1.0) * (HORIZON_REACH - HORIZON_REST);
        let colour = swept(colours, across);
        mesh.colored_vertex(pos2(x, seam), strong(colour, HORIZON_ALPHA.0));
        mesh.colored_vertex(pos2(x, seam - height / 3.0), strong(colour, HORIZON_ALPHA.1));
        mesh.colored_vertex(pos2(x, seam - height), Color32::TRANSPARENT);
        if column > 0 {
            let here = mesh.vertices.len() as u32 - 3;
            let before = here - 3;
            for row in 0..2 {
                mesh.add_triangle(before + row, here + row, here + row + 1);
                mesh.add_triangle(before + row, here + row + 1, before + row + 1);
            }
        }
    }
    painter.add(egui::Shape::mesh(mesh));
    // The edge brightens with the bass.
    let bass = levels.iter().take(6).copied().sum::<f32>() / levels.len().clamp(1, 6) as f32;
    let edge = swept(colours, 0.0);
    painter.hline(
        bar.x_range(),
        seam,
        egui::Stroke::new(1.5, strong(edge, 0.5 + 0.4 * bass.clamp(0.0, 1.0))),
    );
}

/// The idle stage, drawn over the controls once the pointer has been
/// still: the bar dims and bars of the music rise from its foot across its
/// whole width, the bass in the middle. Clicks still reach the controls.
fn idle_stage(app: &mut App, ui: &egui::Ui, bar: Rect, fill: Color32) {
    let shown = app.stage_shown;
    let Some(levels) = app.glow_levels.as_ref().filter(|_| shown > 0.0) else {
        return;
    };
    let painter = ui.painter().with_clip_rect(bar);
    painter.rect_filled(bar, 0.0, fill.gamma_multiply(STAGE_DIM * shown));
    let dark = ui.visuals().dark_mode;
    let colours = vis_colours(app.now_playing_palette(), app.palette.accent, dark);
    let strength = if dark { 1.0 } else { LIGHT_STRENGTH };
    let count = (bar.width() / STAGE_PITCH).floor().max(1.0) as usize;
    let left = bar.center().x - count as f32 * STAGE_PITCH / 2.0;
    let reach = bar.height() * STAGE_REACH;
    let mut mesh = egui::Mesh::default();
    for index in 0..count {
        let x = left + index as f32 * STAGE_PITCH + (STAGE_PITCH - STAGE_WIDTH) / 2.0;
        let across = ((x + STAGE_WIDTH / 2.0 - bar.center().x).abs() / (bar.width() / 2.0)).clamp(0.0, 1.0);
        let level = mirrored_level(levels, across).clamp(0.0, 1.0);
        let height = 4.0 + level * (reach - 4.0);
        let colour = swept(&colours, across);
        let alpha = (STAGE_ALPHA * shown * strength).clamp(0.0, 1.0);
        shaded(
            &mut mesh,
            Rect::from_min_max(pos2(x, bar.bottom() - height), pos2(x + STAGE_WIDTH, bar.bottom())),
            colour.gamma_multiply(alpha),
            colour.gamma_multiply(alpha * 0.55),
        );
    }
    painter.add(egui::Shape::mesh(mesh));
}

/// How the visualizer and the waveform seek bar share the bar this frame:
/// `None` unless both are shown.
fn alongside_wave(
    app: &mut App,
    now: Option<&NowPlaying>,
) -> Option<crate::settings::VisWithWave> {
    let wave = now.is_some_and(|now| app.seek_wave(&now.uri).is_some());
    seek_bar_look(app.settings.player_bar_vis, app.settings.vis_with_wave, wave)
}

/// The look beside the waveform seek bar for the visualizer `vis` and the
/// look chosen in Settings: none unless both a visualizer and a waveform
/// show. Only `Strip` moves the seek bar.
pub(crate) fn seek_bar_look(
    vis: crate::settings::PlayerBarVis,
    look: crate::settings::VisWithWave,
    wave: bool,
) -> Option<crate::settings::VisWithWave> {
    (vis != crate::settings::PlayerBarVis::Off && wave).then_some(look)
}

/// How much of the bar's height the visualizer's box leaves clear above
/// it, and again below.
const VIS_CLEAR_SHARE: f32 = 1.0 / 6.0;
/// How far a spectrum bar's glow reaches past the bar, up and down.
const GLOW_SPREAD: f32 = 3.0;

/// The invisible box the visualizer keeps to: as wide as `rect`, two thirds
/// of its height and centred in it, its edges on whole pixels so nothing
/// drawn inside can bleed a pixel past them at any scaling.
fn vis_box(rect: Rect, pixels_per_point: f32) -> Rect {
    let clear = rect.height() * VIS_CLEAR_SHARE;
    let ppp = pixels_per_point.max(0.1);
    let top = ((rect.top() + clear) * ppp).ceil() / ppp;
    let bottom = ((rect.bottom() - clear) * ppp).floor() / ppp;
    let left = (rect.left() * ppp).ceil() / ppp;
    let right = (rect.right() * ppp).floor() / ppp;
    Rect::from_min_max(pos2(left, top), pos2(right, bottom.max(top)))
}

/// A veil of the bar's own colour, whole over the seek bar and fading to
/// nothing around it, so the visualizer is gone where the seek bar is and
/// comes back softly around it.
fn fade_veil(seek: Rect, fill: Color32) -> egui::Mesh {
    let xs = [
        seek.left() - FADE_CLEAR.x - FADE_RAMP.x,
        seek.left() - FADE_CLEAR.x,
        seek.right() + FADE_CLEAR.x,
        seek.right() + FADE_CLEAR.x + FADE_RAMP.x,
    ];
    let ys = [
        seek.top() - FADE_CLEAR.y - FADE_RAMP.y,
        seek.top() - FADE_CLEAR.y,
        seek.bottom() + FADE_CLEAR.y,
        seek.bottom() + FADE_CLEAR.y + FADE_RAMP.y,
    ];
    let mut mesh = egui::Mesh::default();
    for (row, y) in ys.iter().enumerate() {
        for (column, x) in xs.iter().enumerate() {
            let inside = (1..=2).contains(&row) && (1..=2).contains(&column);
            let colour = if inside { fill } else { Color32::TRANSPARENT };
            mesh.colored_vertex(pos2(*x, *y), colour);
        }
    }
    for row in 0..3u32 {
        for column in 0..3u32 {
            let corner = row * 4 + column;
            mesh.add_triangle(corner, corner + 1, corner + 5);
            mesh.add_triangle(corner, corner + 5, corner + 4);
        }
    }
    mesh
}

/// The groups of a computer's bar that each stand on a soft box while the
/// visualizer paints behind them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Group {
    /// The play buttons' tiles.
    Transport,
    /// The cover and the song's words.
    Song,
    /// The seek bar and its times.
    Seek,
    /// The volume and the mute tile.
    Extras,
}

/// How far a group's box reaches past what the group draws, how round its
/// corners are, how far past that its edge fades out, and how strongly it
/// covers the visualizer under it.
const BOX_MARGIN: f32 = 10.0;
const BOX_RADIUS: f32 = 10.0;
const BOX_FEATHER: f32 = 12.0;
const BOX_ALPHA: f32 = 0.85;
/// How many steps each of a box's rounded corners takes.
const BOX_CORNER_STEPS: usize = 4;
/// Where the boxes painted this frame are kept, for the tests to read.
const BOXES_ID: &str = "player-bar-boxes";

/// Each group's box, from what it drew: solid [`BOX_MARGIN`] past it, then
/// fading out over [`BOX_FEATHER`], as `(group, solid, reach)`. Toward
/// another group's box less than both reaches away, a side reaches only
/// halfway across the gap between them, solid and fade in the same shares,
/// so boxes of different groups meet at most, in the middle of the gap the
/// bar's scale sets between them (round 181: at [`GROUP_GAP`] the margins
/// overlapped into a darker stripe).
fn box_rects(groups: &[(Group, Rect)]) -> Vec<(Group, Rect, Rect)> {
    let whole = BOX_MARGIN + BOX_FEATHER;
    groups
        .iter()
        .map(|&(group, used)| {
            // Left, right, top, bottom.
            let mut room = [whole; 4];
            for &(other, near) in groups {
                if other == group {
                    continue;
                }
                let across = (near.left() - used.right()).max(used.left() - near.right());
                let down = (near.top() - used.bottom()).max(used.top() - near.bottom());
                if across >= 2.0 * whole || down >= 2.0 * whole {
                    continue;
                }
                // Apart along whichever way they stand further apart.
                let half = (across.max(down) / 2.0).max(0.0);
                let side = if across >= down {
                    usize::from(near.center().x > used.center().x)
                } else {
                    2 + usize::from(near.center().y > used.center().y)
                };
                room[side] = room[side].min(half);
            }
            let margin = room.map(|room| room * BOX_MARGIN / whole);
            let out = |by: [f32; 4]| {
                Rect::from_min_max(
                    pos2(used.left() - by[0], used.top() - by[2]),
                    pos2(used.right() + by[1], used.bottom() + by[3]),
                )
            };
            (group, out(margin), out(room))
        })
        .collect()
}

/// A soft box of the bar's colour over `rect`, its corners rounded: most of
/// the way solid, then fading to nothing out to `reach` around it.
/// egui can't read back what is already drawn, so a real blur of the
/// visualizer behind the controls isn't possible; this see-through fill
/// stands in for one, calming the visualizer where the controls are.
fn soft_box(rect: Rect, reach: Rect, fill: Color32) -> egui::Mesh {
    let solid = fill.gamma_multiply(BOX_ALPHA);
    // How far it fades out on each side.
    let (left, right) = (rect.left() - reach.left(), reach.right() - rect.right());
    let (top, bottom) = (rect.top() - reach.top(), reach.bottom() - rect.bottom());
    let radius = BOX_RADIUS.min(rect.width() / 2.0).min(rect.height() / 2.0).max(0.0);
    // The corners' centres and the angle each starts at, going round from
    // the bottom right (y grows downwards).
    let corners = [
        (pos2(rect.right() - radius, rect.bottom() - radius), 0.0),
        (pos2(rect.left() + radius, rect.bottom() - radius), 0.5),
        (pos2(rect.left() + radius, rect.top() + radius), 1.0),
        (pos2(rect.right() - radius, rect.top() + radius), 1.5),
    ];
    let mut mesh = egui::Mesh::default();
    mesh.colored_vertex(rect.center(), solid);
    for (centre, start) in corners {
        for step in 0..=BOX_CORNER_STEPS {
            let turn =
                (start + 0.5 * step as f32 / BOX_CORNER_STEPS as f32) * std::f32::consts::PI;
            let out = vec2(turn.cos(), turn.sin());
            let feather = vec2(
                out.x * if out.x > 0.0 { right } else { left },
                out.y * if out.y > 0.0 { bottom } else { top },
            );
            mesh.colored_vertex(centre + out * radius, solid);
            mesh.colored_vertex(centre + out * radius + feather, Color32::TRANSPARENT);
        }
    }
    let points = (corners.len() * (BOX_CORNER_STEPS + 1)) as u32;
    for point in 0..points {
        let next = (point + 1) % points;
        let (inner, outer) = (1 + 2 * point, 2 + 2 * point);
        let (next_inner, next_outer) = (1 + 2 * next, 2 + 2 * next);
        mesh.add_triangle(0, inner, next_inner);
        mesh.add_triangle(inner, outer, next_outer);
        mesh.add_triangle(inner, next_outer, next_inner);
    }
    mesh
}

/// Keeps what boxes this frame painted, and around which groups.
fn set_painted_boxes(ctx: &egui::Context, boxes: Vec<(Group, Rect, Rect)>) {
    ctx.data_mut(|data| data.insert_temp(egui::Id::new(BOXES_ID), boxes));
}

/// The boxes the bar painted in its last frame, each with its group, its
/// solid part and how far it fades out: none while the visualizer is off
/// or at rest, or with the boxes turned off.
#[cfg(all(test, feature = "demo"))]
pub(crate) fn painted_boxes(ctx: &egui::Context) -> Vec<(Group, Rect, Rect)> {
    ctx.data(|data| data.get_temp::<Vec<(Group, Rect, Rect)>>(egui::Id::new(BOXES_ID)))
        .unwrap_or_default()
}

/// Steps the bands the moving seek bar shows: the spectrum of the sound
/// playing now, evened out for loudness, falling smoothly to rest on a
/// pause or between songs. Returns whether they still move.
pub(crate) fn strip_step(app: &mut App, sounding: bool) -> bool {
    let now = std::time::Instant::now();
    if !sounding && app.player_bar_analyser.settled() {
        app.strip_levels = None;
        app.strip_last = None;
        return false;
    }
    let samples = if sounding {
        app.winamp
            .tap
            .window(crate::vis::WIDE_SAMPLES, app.visualizer_lag())
    } else {
        Vec::new()
    };
    let levels = app.player_bar_analyser.step(&samples, now);
    let elapsed = app
        .strip_last
        .map_or(1.0 / 60.0, |last| {
            now.saturating_duration_since(last).as_secs_f32()
        })
        .min(0.25);
    app.strip_last = Some(now);
    app.strip_levels = Some(app.strip_gain.step(&levels, elapsed));
    true
}

/// The frame rate the moving seek bar asks for: the visualizers' own, but
/// no more than 30 a second while the window is not in front, such as
/// while a game is.
pub(crate) fn strip_fps(rate: Option<u32>, focused: bool) -> Option<u32> {
    const AWAY: u32 = 30;
    match rate {
        Some(rate) if !focused && (rate == 0 || rate > AWAY) => Some(AWAY),
        rate => rate,
    }
}

/// What the bar's visualizer did this frame.
#[derive(Clone, Copy, Debug)]
struct VisFrame {
    /// It still moves, and wants frames.
    moving: bool,
    /// It painted behind the controls, so they stand on their boxes.
    painted: bool,
}

/// Draws the chosen spectrum or waveform of the song playing on this
/// computer across `rect`, in colours drawn from the cover. It reads the
/// same post-equalizer, pre-volume sound as the mini player's visualizer,
/// so the volume never moves it. Says whether it is still moving, and
/// whether it painted anything behind the controls.
fn visualizer(app: &mut App, ui: &egui::Ui, rect: Rect, now: Option<&NowPlaying>) -> VisFrame {
    use crate::settings::VisWithWave;
    use crate::vis;
    let mode = app.settings.player_bar_vis;
    let sounding = app.visualizer_sounding(now);
    // The seek bar moves in its place, and needs the frames until its
    // bars have settled. Nothing is painted behind the controls.
    if alongside_wave(app, now) == Some(VisWithWave::Strip) {
        return VisFrame {
            moving: strip_step(app, sounding),
            painted: false,
        };
    }
    app.strip_levels = None;
    let rect = vis_box(rect, ui.ctx().pixels_per_point());
    let dark = ui.visuals().dark_mode;
    let art = app.now_playing_palette();
    let accent = app.palette.accent;
    // Both: the bars take the cover's second colour and the line the rest,
    // so the two read apart.
    let (colours, bars) = if mode.spectrum() && mode.waveform() {
        both_colours(art, accent, dark)
    } else {
        let colours = vis_colours(art, accent, dark);
        (colours.clone(), colours)
    };
    // Over a light bar the same colour paints more strongly, or white
    // would wash it out.
    let strength = if dark { 1.0 } else { LIGHT_STRENGTH };
    let painter = ui.painter().with_clip_rect(rect);
    let mut moving = false;
    let mut painted = false;
    if mode.spectrum() && (sounding || !app.player_bar_analyser.settled()) {
        let samples = if sounding {
            app.winamp
                .tap
                .window(vis::WIDE_SAMPLES, app.visualizer_lag())
        } else {
            Vec::new()
        };
        let levels = app
            .player_bar_analyser
            .step(&samples, std::time::Instant::now());
        let peaks = app.player_bar_analyser.peaks();
        spectrum(&painter, rect, &levels, &peaks, &bars, strength);
        moving |= sounding || !app.player_bar_analyser.settled();
        painted = true;
    }
    if mode.waveform() && sounding {
        // Winamp's scope with a column every eight points or so.
        let count = (rect.width() / 8.0).clamp(75.0, 320.0) as usize;
        let samples = app
            .winamp
            .tap
            .window(count * vis::SCOPE_STEP, app.visualizer_lag());
        waveform(
            &painter,
            rect,
            &vis::scope_line(&samples, count),
            &colours,
            strength,
        );
        moving = true;
        painted = true;
    }
    VisFrame { moving, painted }
}

/// The visualizer's colours, swept across from the bass to the treble. With
/// colour from album art they are the cover's own: its hues in the cover's
/// order, then its grey, drawn as a plain grey even when it is a near-black
/// with a cast, so the bass carries a hue whenever the cover has
/// one. Otherwise they are the theme's accent for the bass, and the same
/// turned a sixth of the way round the colour wheel for the treble. Each hue
/// is made vivid, then all are kept to a band of
/// brightness, so the words the bars pass behind always stand out: no lighter
/// than [`DARK_CEILING`] under the dark theme's white text, no darker than
/// [`LIGHT_FLOOR`] under the light theme's dark text.
fn vis_colours(art: Option<&[[u8; 3]]>, accent: Color32, dark: bool) -> Vec<Color32> {
    use crate::images::has_hue;
    use egui::ecolor::Hsva;
    let keep = |mut colour: Hsva, vivid: bool| {
        colour.s = if vivid { colour.s.max(0.55) } else { 0.0 };
        colour.v = 1.0;
        colour.a = 1.0;
        within_brightness(Color32::from(colour), dark)
    };
    if let Some(art) = art.filter(|art| !art.is_empty()) {
        let colours = |vivid: bool| {
            art.iter()
                .filter(move |&&rgb| has_hue(rgb) == vivid)
                .map(move |&rgb| keep(Hsva::from_srgb(rgb), vivid))
        };
        return colours(true).chain(colours(false)).collect();
    }
    let low = Hsva::from(accent);
    let mut high = low;
    high.h = (high.h + 1.0 / 6.0).fract();
    vec![keep(low, true), keep(high, true)]
}

/// The line's colours and the bars', with both drawn. The bars take the
/// cover's second colour, found as its first is (the colour the bar is
/// tinted with): the heaviest of the cover's other colours by the same
/// weighing, far enough from the first to tell apart
/// ([`crate::images::art_palette`]). The line sweeps across the cover's
/// colours without it, so the two read apart in the cover's own colours.
/// A cover with one colour, or no colour from album art, leaves the line
/// its usual colours and turns the bars' across the wheel ([`under_line`]).
fn both_colours(
    art: Option<&[[u8; 3]]>,
    accent: Color32,
    dark: bool,
) -> (Vec<Color32>, Vec<Color32>) {
    if let Some(art) = art.filter(|art| art.len() >= 2) {
        let rest: Vec<[u8; 3]> = art
            .iter()
            .enumerate()
            .filter(|(index, _)| *index != 1)
            .map(|(_, colour)| *colour)
            .collect();
        return (
            vis_colours(Some(&rest), accent, dark),
            vis_colours(Some(&art[1..2]), accent, dark),
        );
    }
    let line = vis_colours(art, accent, dark);
    let bars = under_line(&line, accent, dark);
    (line, bars)
}

/// The bars' colours under the waveform, with both drawn: each of the
/// cover's colours turned across the colour wheel, so the bars read apart
/// from the line, which keeps the cover's own; a grey turns into the accent.
/// Kept to the same band of brightness, so the words still stand out.
fn under_line(colours: &[Color32], accent: Color32, dark: bool) -> Vec<Color32> {
    use egui::ecolor::Hsva;
    colours
        .iter()
        .map(|colour| {
            let colour = Hsva::from(*colour);
            let mut turned = if colour.s < 0.15 {
                Hsva::from(accent)
            } else {
                Hsva {
                    h: (colour.h + 0.5).fract(),
                    ..colour
                }
            };
            turned.s = turned.s.max(0.55);
            turned.v = 1.0;
            turned.a = 1.0;
            within_brightness(Color32::from(turned), dark)
        })
        .collect()
}

/// The colour `at` the given fraction of the way along `colours`, from the
/// first at 0 to the last at 1.
pub(super) fn swept(colours: &[Color32], at: f32) -> Color32 {
    let Some(last) = colours.len().checked_sub(1) else {
        return Color32::TRANSPARENT;
    };
    if last == 0 {
        return colours[0];
    }
    let place = at.clamp(0.0, 1.0) * last as f32;
    let index = (place as usize).min(last - 1);
    colours[index].lerp_to_gamma(colours[index + 1], place - index as f32)
}

/// The most luminance a visualizer colour has under the dark theme, and the
/// band it is kept in under the light theme, as relative luminance from 0
/// to 1. On white the colour must be dark enough to show at all yet light
/// enough that dark words stay clear over it.
const DARK_CEILING: f32 = 0.35;
const LIGHT_FLOOR: f32 = 0.2;
const LIGHT_CEILING: f32 = 0.4;

/// The lightness, in OKLab, of the waveform's bass and brightest sound:
/// even steps between, brighter sound lighter, all kept inside the band
/// the theme's text reads against.
const WAVE_LIGHTNESS_DARK: [f32; 2] = [0.50, 0.70];
const WAVE_LIGHTNESS_LIGHT: [f32; 2] = [0.60, 0.72];
/// How far, in degrees, the theme's waveform turns from the accent's hue
/// either way between bass and bright sound.
const WAVE_HUE_TURN: f32 = 60.0;
/// The least chroma of the theme's waveform, so a grey accent still turns.
const WAVE_LEAST_CHROMA: f32 = 0.11;
/// The rainbow's hues, bass to bright (red to blue), and its chroma.
const RAINBOW_HUES: [f32; 2] = [30.0, 265.0];
const RAINBOW_CHROMA: f32 = 0.14;

/// A waveform bar's colour for sound at `tone` on the colour scale, 0 bass
/// to 1 bright: about the theme's `accent`, turning its hue either way, or
/// with no accent the rainbow from red to blue. Lightness rises evenly
/// with the tone, so no colour reads as louder than another.
pub(super) fn wave_colour(accent: Option<Color32>, dark: bool, tone: f32) -> Color32 {
    let tone = tone.clamp(0.0, 1.0);
    let [bass, bright] = if dark {
        WAVE_LIGHTNESS_DARK
    } else {
        WAVE_LIGHTNESS_LIGHT
    };
    let lightness = bass + (bright - bass) * tone;
    let (chroma, hue) = match accent {
        Some(accent) => {
            let [_, a, b] = oklab(accent);
            let turn = (tone - 0.5) * 2.0 * WAVE_HUE_TURN.to_radians();
            (a.hypot(b).max(WAVE_LEAST_CHROMA), b.atan2(a) + turn)
        }
        None => {
            let [from, to] = RAINBOW_HUES;
            (RAINBOW_CHROMA, (from + (to - from) * tone).to_radians())
        }
    };
    // Less chroma until the colour can be shown.
    let mut chroma = chroma;
    loop {
        let lab = [lightness, chroma * hue.cos(), chroma * hue.sin()];
        if let Some(colour) = from_oklab(lab) {
            return colour;
        }
        if chroma < 0.005 {
            return from_oklab([lightness, 0.0, 0.0]).unwrap_or(Color32::GRAY);
        }
        chroma *= 0.92;
    }
}

/// `colour` in OKLab: lightness, then green to red, then blue to yellow.
fn oklab(colour: Color32) -> [f32; 3] {
    let linear = egui::Rgba::from(colour);
    let [r, g, b] = [linear.r(), linear.g(), linear.b()];
    let l = (0.412_221_46 * r + 0.536_332_55 * g + 0.051_445_995 * b).cbrt();
    let m = (0.211_903_5 * r + 0.680_699_5 * g + 0.107_396_96 * b).cbrt();
    let s = (0.088_302_46 * r + 0.281_718_85 * g + 0.629_978_7 * b).cbrt();
    [
        0.210_454_26 * l + 0.793_617_8 * m - 0.004_072_047 * s,
        1.977_998_5 * l - 2.428_592_2 * m + 0.450_593_7 * s,
        0.025_904_037 * l + 0.782_771_77 * m - 0.808_675_77 * s,
    ]
}

/// The colour at an OKLab point, or None outside what a screen shows.
fn from_oklab([lightness, a, b]: [f32; 3]) -> Option<Color32> {
    let l = (lightness + 0.396_337_78 * a + 0.215_803_76 * b).powi(3);
    let m = (lightness - 0.105_561_346 * a - 0.063_854_17 * b).powi(3);
    let s = (lightness - 0.089_484_18 * a - 1.291_485_5 * b).powi(3);
    let rgb = [
        4.076_741_7 * l - 3.307_711_6 * m + 0.230_969_94 * s,
        -1.268_438 * l + 2.609_757_4 * m - 0.341_319_38 * s,
        -0.004_196_086_3 * l - 0.703_418_6 * m + 1.707_614_7 * s,
    ];
    let slack = 1e-3;
    rgb.iter()
        .all(|channel| (-slack..=1.0 + slack).contains(channel))
        .then(|| {
            let [r, g, b] = rgb.map(|channel| channel.clamp(0.0, 1.0));
            Color32::from(egui::Rgba::from_rgb(r, g, b))
        })
}

/// `colour` with its hue kept and its brightness moved into the band the
/// theme's text reads against: darkened towards black when too light,
/// lightened towards white when too dark.
fn within_brightness(colour: Color32, dark: bool) -> Color32 {
    let linear = egui::Rgba::from(colour);
    let luminance = 0.2126 * linear.r() + 0.7152 * linear.g() + 0.0722 * linear.b();
    let ceiling = if dark { DARK_CEILING } else { LIGHT_CEILING };
    let adjusted = if luminance > ceiling {
        linear * (ceiling / luminance)
    } else if !dark && luminance < LIGHT_FLOOR {
        let toward_white = (LIGHT_FLOOR - luminance) / (1.0 - luminance).max(f32::EPSILON);
        egui::Rgba::from_rgb(
            linear.r() + (1.0 - linear.r()) * toward_white,
            linear.g() + (1.0 - linear.g()) * toward_white,
            linear.b() + (1.0 - linear.b()) * toward_white,
        )
    } else {
        linear
    };
    Color32::from(egui::Rgba::from_rgb(
        adjusted.r(),
        adjusted.g(),
        adjusted.b(),
    ))
}

/// Adds a rectangle shaded from `top` to `bottom`.
fn shaded(mesh: &mut egui::Mesh, rect: Rect, top: Color32, bottom: Color32) {
    let base = mesh.vertices.len() as u32;
    mesh.colored_vertex(rect.left_top(), top);
    mesh.colored_vertex(rect.right_top(), top);
    mesh.colored_vertex(rect.right_bottom(), bottom);
    mesh.colored_vertex(rect.left_bottom(), bottom);
    mesh.add_triangle(base, base + 1, base + 2);
    mesh.add_triangle(base, base + 2, base + 3);
}

/// Bars rising from the foot of the player bar, swept across the
/// visualizer's colours from the bass to the treble, with a soft glow and a
/// peak cap hanging above each.
fn spectrum(
    painter: &egui::Painter,
    rect: Rect,
    levels: &[f32],
    peaks: &[f32],
    colours: &[Color32],
    strength: f32,
) {
    // The glow reaches past each bar; keep it, and the caps, in `rect`.
    let rect = rect.shrink2(vec2(SPECTRUM_GAP, GLOW_SPREAD));
    let bands = levels.len() as f32;
    let width = (rect.width() - SPECTRUM_GAP * (bands - 1.0)) / bands;
    // A full band reaches the top, with room above for its cap.
    let reach = (rect.height() - PEAK_GAP - PEAK_HEIGHT - 1.0).max(0.0);
    let mut mesh = egui::Mesh::default();

    for (index, (level, peak)) in levels.iter().zip(peaks).enumerate() {
        let left = rect.left() + index as f32 * (width + SPECTRUM_GAP);
        let colour = swept(colours, index as f32 / (bands - 1.0));
        let height = level.clamp(0.0, 1.0) * reach;
        if height >= 1.0 {
            let bar = Rect::from_min_max(
                pos2(left, rect.bottom() - height),
                pos2(left + width, rect.bottom()),
            );
            // The glow: the bar again, wider and fainter.
            shaded(
                &mut mesh,
                bar.expand2(vec2(SPECTRUM_GAP, GLOW_SPREAD)),
                colour.gamma_multiply(GLOW_ALPHA * strength * 0.3),
                colour.gamma_multiply(GLOW_ALPHA * strength),
            );
            let (foot, top) = (SPECTRUM_ALPHA.0 * strength, SPECTRUM_ALPHA.1 * strength);
            shaded(
                &mut mesh,
                bar,
                colour.gamma_multiply(foot + (top - foot) * level),
                colour.gamma_multiply(foot),
            );
        }
        let cap = peak.clamp(0.0, 1.0) * reach;
        if cap >= 2.0 {
            let y = rect.bottom() - cap - PEAK_GAP;
            shaded(
                &mut mesh,
                Rect::from_min_max(pos2(left, y - PEAK_HEIGHT), pos2(left + width, y)),
                colour.gamma_multiply(PEAK_ALPHA),
                colour.gamma_multiply(PEAK_ALPHA),
            );
        }
    }
    painter.add(egui::Shape::mesh(mesh));
}

/// The wave as a neon line in layers of glow, swept across the visualizer's
/// colours from the bass to the treble, over a faint shading down to the
/// midline and a dim mirrored echo.
fn waveform(
    painter: &egui::Painter,
    rect: Rect,
    trace: &[f32],
    colours: &[Color32],
    strength: f32,
) {
    if trace.len() < 2 {
        return;
    }
    // The widest glow is a line `WAVE_LAYERS[0].0` across: half of it, and
    // a pixel for its soft edge, stay inside `rect` at a full swing.
    let spread = WAVE_LAYERS[0].0 / 2.0 + 1.0;
    let rect = rect.shrink(spread);
    let reach = (rect.height() / 2.0).max(0.0);
    let step = rect.width() / (trace.len() - 1) as f32;
    let midline = rect.center().y;
    let point = |index: usize, value: f32| {
        pos2(
            rect.left() + index as f32 * step,
            midline - value.clamp(-1.0, 1.0) * reach,
        )
    };
    let colour_at = |index: usize| swept(colours, index as f32 / (trace.len() - 1) as f32);

    // The shading between the wave and the midline.
    let mut mesh = egui::Mesh::default();
    for index in 0..trace.len() - 1 {
        let colour = colour_at(index).gamma_multiply(WAVE_FILL_ALPHA * strength);
        let base = mesh.vertices.len() as u32;
        mesh.colored_vertex(point(index, trace[index]), colour);
        mesh.colored_vertex(point(index + 1, trace[index + 1]), colour);
        mesh.colored_vertex(pos2(point(index + 1, 0.0).x, midline), Color32::TRANSPARENT);
        mesh.colored_vertex(pos2(point(index, 0.0).x, midline), Color32::TRANSPARENT);
        mesh.add_triangle(base, base + 1, base + 2);
        mesh.add_triangle(base, base + 2, base + 3);
    }
    painter.add(egui::Shape::mesh(mesh));

    // Short runs of line, so the colour can sweep along the wave.
    let run = 8;
    let stroke = |mirror: f32, width: f32, alpha: f32| {
        let mut start = 0;
        while start < trace.len() - 1 {
            let end = (start + run).min(trace.len() - 1);
            let points = (start..=end)
                .map(|index| point(index, trace[index] * mirror))
                .collect();
            let colour = colour_at((start + end) / 2).gamma_multiply(alpha);
            painter.add(egui::Shape::line(points, egui::Stroke::new(width, colour)));
            start = end;
        }
    };
    stroke(-0.6, 1.0, WAVE_ECHO_ALPHA);
    for (width, alpha) in WAVE_LAYERS {
        stroke(1.0, width, alpha);
    }
}

/// Ease the final fill's RGB. Untinted custom panels keep their alpha while
/// the colour returns to the panel colour.
fn eased_fill(ctx: &egui::Context, panel: Color32, tint: Option<Color32>) -> Color32 {
    let target = tint.map_or(panel, |tint| super::blend(panel, tint, TINT_STRENGTH));
    // Color32 stores premultiplied RGB, so interpolate unmultiplied channels.
    let [r, g, b, _] = target.to_srgba_unmultiplied();
    // A new pass after sign-out gets new ids without clearing other animations.
    let pass = ctx.cumulative_pass_nr();
    let session = ctx.data_mut(|data| {
        *data.get_temp_mut_or_insert_with(egui::Id::new(TINT_SESSION_ID), || pass)
    });
    let channel = |axis: &'static str, value: u8| {
        ctx.animate_value_with_time(
            egui::Id::new(("player-bar-tint", session, axis)),
            f32::from(value),
            crate::motion::seconds(ctx, TINT_FADE_SECONDS),
        )
        .round() as u8
    };
    let eased = [channel("r", r), channel("g", g), channel("b", b)];
    if eased == [r, g, b] {
        target
    } else {
        Color32::from_rgba_unmultiplied(eased[0], eased[1], eased[2], target.a())
    }
}

/// The playing song in `region`: its cover, words and heart, or, when
/// `compact`, its cover and heart alone, the words going over the seek bar.
/// Returns what it drew over.
/// The parts of the song's place in the player bar, each laid and drawn
/// on its own, so their order is a list ([`SongLook::pieces`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SongPiece {
    /// Save to Liked Songs; on a liked song, its checklist of playlists.
    Heart,
    /// The checklist of Liked Songs and the playlists, for any song.
    Add,
    /// The cover, with the arrow that docks it large and back.
    Cover,
    /// The title and the artists.
    Words,
}

/// A computer's bar, left to right (round 177): past the play buttons'
/// loop, the heart, larger, and the add button, then the cover and the
/// words.
pub(crate) const BAR_SONG: [SongPiece; 4] = [
    SongPiece::Heart,
    SongPiece::Add,
    SongPiece::Cover,
    SongPiece::Words,
];
/// The stacked bar's (a phone's, or a narrow window's): the cover, the
/// words and the heart just past them, as before round 177.
const STACKED_SONG: [SongPiece; 3] = [SongPiece::Cover, SongPiece::Words, SongPiece::Heart];

/// Before the stacked bar's first piece.
const SONG_LEAD: f32 = 4.0;
/// The cover's side in the stacked bar, and the least in a computer's.
const COVER_LEAST: f32 = 56.0;
/// The add button's room in the stacked bar's look, and its icon.
const ADD_SLOT: f32 = 32.0;
const ADD_ICON: f32 = 20.0;
/// The words' height in the stacked bar, centred up and down: two lines,
/// the title and the artists. A computer's bar gives its words the bar's
/// height but for [`WORDS_MARGIN`] above and below, and lays them out by
/// [`words_plan`] (round 181).
const WORDS_HEIGHT: f32 = 36.0;
const WORDS_MARGIN: f32 = 4.0;
/// The space between the song's lines in a computer's bar: the title, the
/// album and the artists close together, and where the song plays from a
/// larger gap over them, so they read as one and three. Each line's own
/// leading adds about a small gap of the bar's scale of clear room, so
/// these read as [`GAP`] and [`GROUP_GAP`].
const LINE_GAP: f32 = 2.0;
const FROM_GAP: f32 = LINE_GAP + GAP;
/// The room a computer's bar gives the heart and the add button past their
/// icons on either side: their presses, the bar's height, stay apart.
const ICON_SLACK: f32 = 3.0;
/// The share of the heart's side left clear on either side of what it
/// draws: it is drawn from 1 to 23 of 24. The circled plus's ring, smoothed,
/// reads out to the edge of its icon (measured in her bar's pictures at 1
/// and 0.8 pixels a point), so it has none.
const ICON_MARGIN: f32 = 1.0 / 24.0;

/// The cover's side in a computer's bar `height` tall: the room above and
/// below it is half what it was before round 177, when the cover was 56
/// points at any height; the bar keeps its height.
pub(crate) fn bar_cover_side(height: f32) -> f32 {
    COVER_LEAST + (height - COVER_LEAST).max(0.0) / 2.0
}

/// How the song's place is laid out: its pieces in order and their sizes.
#[derive(Clone, Copy, Debug)]
pub(crate) struct SongLook {
    /// The pieces, the first `count` of them in order.
    list: [SongPiece; 4],
    count: usize,
    pub(crate) cover: f32,
    /// The heart's room and its icon.
    heart: (f32, f32),
    /// A computer's bar (round 181): the pieces stand on the bar's scale,
    /// [`GAP`] apart within the heart and add button and within the cover
    /// and the words, [`GROUP_GAP`] between those two and at either end,
    /// measured between what is drawn, not between their rooms; and the
    /// words read the album between the title and the artists.
    scaled: bool,
}

impl SongLook {
    /// A computer's bar `height` tall. `compact`, a narrow window's, with
    /// the words over the seek bar: the cover keeps its old 56 points, so
    /// the seek bar keeps room for them.
    pub(crate) fn bar(height: f32, compact: bool) -> Self {
        Self {
            list: BAR_SONG,
            count: BAR_SONG.len(),
            cover: if compact {
                COVER_LEAST
            } else {
                bar_cover_side(height)
            },
            heart: (36.0, 22.0),
            scaled: true,
        }
    }

    /// The stacked bar.
    fn stacked() -> Self {
        Self {
            list: [
                STACKED_SONG[0],
                STACKED_SONG[1],
                STACKED_SONG[2],
                SongPiece::Heart,
            ],
            count: STACKED_SONG.len(),
            cover: COVER_LEAST,
            heart: (30.0, 17.0),
            scaled: false,
        }
    }

    /// Its pieces, in order.
    pub(crate) fn pieces(&self) -> &[SongPiece] {
        &self.list[..self.count]
    }

    /// The same sizes, with `pieces` in their order instead (at most four,
    /// as an arranged bar gives them).
    pub(crate) fn with_pieces(mut self, pieces: &[SongPiece]) -> Self {
        self.count = pieces.len().min(self.list.len());
        self.list[..self.count].copy_from_slice(&pieces[..self.count]);
        self
    }

    /// A piece's room across, but for the words, which take what is left.
    fn across(self, piece: SongPiece) -> Option<f32> {
        match piece {
            SongPiece::Heart if self.scaled => Some(self.heart.1 + 2.0 * ICON_SLACK),
            SongPiece::Add if self.scaled => Some(ADD_ICON + 2.0 * ICON_SLACK),
            SongPiece::Heart => Some(self.heart.0),
            SongPiece::Add => Some(ADD_SLOT),
            SongPiece::Cover => Some(self.cover),
            SongPiece::Words => None,
        }
    }

    /// A piece's room up and down.
    fn tall(self, piece: SongPiece) -> f32 {
        match piece {
            SongPiece::Heart => self.heart.0,
            SongPiece::Add => ADD_SLOT,
            SongPiece::Cover => self.cover,
            SongPiece::Words => WORDS_HEIGHT,
        }
    }

    /// How far in from either side of its room a piece's drawing starts, in
    /// a computer's bar: its icon's clear margin. The cover and the words
    /// are drawn from the edges of theirs.
    pub(crate) fn inset(self, piece: SongPiece) -> f32 {
        if !self.scaled {
            return 0.0;
        }
        let (icon, margin) = match piece {
            SongPiece::Heart => (self.heart.1, ICON_MARGIN),
            SongPiece::Add => (ADD_ICON, 0.0),
            SongPiece::Cover | SongPiece::Words => return 0.0,
        };
        let across = self.across(piece).unwrap_or(icon);
        (across - icon) / 2.0 + icon * margin
    }

    /// The gap between the rooms of two pieces side by side, so that what
    /// they draw stands [`song_gap`] apart.
    fn room_gap(self, left: SongPiece, right: SongPiece) -> f32 {
        if self.scaled {
            song_gap(left, right) - self.inset(left) - self.inset(right)
        } else {
            stacked_gap(left, right)
        }
    }

    /// The room of the pieces from `from` on, and the gaps before each, but
    /// for the words' own room.
    fn room_of(self, from: usize, before: Option<SongPiece>) -> f32 {
        let mut last = before;
        let mut room = 0.0;
        for &piece in &self.pieces()[from..] {
            if let Some(last) = last {
                room += self.room_gap(last, piece);
            }
            room += self.across(piece).unwrap_or(0.0);
            last = Some(piece);
        }
        room
    }

    /// The least room the song takes: every piece and the gaps between,
    /// the words but for their own room. A computer's bar counts from what
    /// its first and last pieces draw, the rooms past them standing out
    /// into the gaps beside the song.
    pub(crate) fn least(self) -> f32 {
        if self.scaled {
            let pieces = self.pieces();
            let ends = pieces.first().map_or(0.0, |piece| self.inset(*piece))
                + pieces.last().map_or(0.0, |piece| self.inset(*piece));
            self.room_of(0, None) - ends
        } else {
            SONG_LEAD + self.room_of(0, None)
        }
    }
}

/// The scale a computer's bar stands on (round 181): what is drawn stands
/// [`GAP`] apart within a group, the play buttons, the heart and the add
/// button, the cover and the words, a time and the seek bar, the volume's
/// parts; and [`GROUP_GAP`], twice that, between groups.
pub(crate) const GAP: f32 = 8.0;
pub(crate) const GROUP_GAP: f32 = 2.0 * GAP;

/// The gap between what two pieces side by side draw in a computer's bar:
/// the heart and the add button go together, and the cover and the words;
/// any other two stand a group apart.
fn song_gap(left: SongPiece, right: SongPiece) -> f32 {
    let group = |piece: SongPiece| matches!(piece, SongPiece::Heart | SongPiece::Add);
    if group(left) == group(right) {
        GAP
    } else {
        GROUP_GAP
    }
}

/// The gap between two pieces side by side in the stacked bar: the words
/// stand a little apart, the heart and the add button close together.
fn stacked_gap(left: SongPiece, right: SongPiece) -> f32 {
    match (left, right) {
        (_, SongPiece::Words) => 12.0,
        (SongPiece::Words, _) => 6.0,
        (SongPiece::Cover, _) | (_, SongPiece::Cover) => 8.0,
        _ => 2.0,
    }
}

/// Where each of `look`'s pieces stands in `region`, left to right, centred
/// up and down. The words are as wide as `words` (their text, measured, or
/// infinite to take all there is), but leave the pieces after them their
/// room and are never narrower than 40 points. In a computer's bar what the
/// first piece draws starts at the region's left, and what the last draws
/// ends at its right.
pub(crate) fn song_slots(region: Rect, look: SongLook, words: f32) -> Vec<(SongPiece, Rect)> {
    let cy = region.center().y;
    let pieces = look.pieces();
    let lead = match pieces.first() {
        Some(first) if look.scaled => -look.inset(*first),
        _ => SONG_LEAD,
    };
    let trail = match pieces.last() {
        Some(last) if look.scaled => look.inset(*last),
        _ => 0.0,
    };
    let mut x = region.left() + lead;
    let mut slots: Vec<(SongPiece, Rect)> = Vec::with_capacity(pieces.len());
    for (index, &piece) in pieces.iter().enumerate() {
        if let Some(&(last, _)) = slots.last() {
            x += look.room_gap(last, piece);
        }
        let across = match look.across(piece) {
            Some(side) => side,
            None => {
                let after = look.room_of(index + 1, Some(piece)) - trail;
                let room = (region.right() - x - after).max(40.0);
                words.min(room).max(0.0)
            }
        };
        let tall = match piece {
            SongPiece::Words if look.scaled => {
                (region.height() - 2.0 * WORDS_MARGIN).max(WORDS_HEIGHT)
            }
            _ => look.tall(piece),
        };
        slots.push((
            piece,
            Rect::from_min_size(pos2(x, cy - tall / 2.0), vec2(across, tall)),
        ));
        x += across;
    }
    slots
}

/// The arrow over the cover that docks it large at the foot of the
/// Library and, once it is there, the arrow in the same spot that puts it
/// back (round 177): its icon, its name, and what a click makes
/// `art_expanded`.
fn cover_toggle(expanded: bool) -> (Icon, &'static str, bool) {
    if expanded {
        // Translators: Button over the cover in the player bar while the cover is shown large under the Library: shows it small again.
        (Icon::ChevronDown, "Collapse the cover", false)
    } else {
        // Translators: Button over the cover in the player bar: shows the cover large under the Library.
        (Icon::ChevronUp, "Expand the cover", true)
    }
}

/// The song's place in the bar, in `region`, laid out as `look` says:
/// `compact`, its words go over the seek bar instead. Gives back what it
/// drew over.
fn now_playing_block(
    app: &mut App,
    ui: &mut egui::Ui,
    region: Rect,
    now: Option<&NowPlaying>,
    compact: bool,
    look: SongLook,
) -> Rect {
    let palette = app.palette;
    let measured = |ui: &egui::Ui, now: &NowPlaying| {
        let title =
            ui.painter()
                .layout_no_wrap(now.title.clone(), theme::medium(14.0), palette.text);
        let subtitle = ui.painter().layout_no_wrap(
            now.subtitle.clone(),
            theme::regular(12.0),
            palette.secondary,
        );
        title.size().x.max(subtitle.size().x)
    };
    // Only the stacked bar has a piece past the words, which follows the
    // text itself, so it stays attached to the title.
    let words_wanted = match now {
        Some(now) if !compact && look.pieces().last() != Some(&SongPiece::Words) => {
            measured(ui, now).ceil()
        }
        _ => f32::INFINITY,
    };
    // From a whole pixel, so the heart's and the add button's icons, which
    // egui draws on whole pixels, round alike wherever the song stands.
    let pixels = ui.ctx().pixels_per_point();
    let region = if look.scaled {
        region.translate(vec2((region.left() * pixels).round() / pixels - region.left(), 0.0))
    } else {
        region
    };
    let slots = song_slots(region, look, words_wanted);
    let slot = |piece: SongPiece| {
        slots
            .iter()
            .find(|(each, _)| *each == piece)
            .map(|(_, rect)| *rect)
    };
    // An arranged bar may leave out the cover or the words, or set them
    // apart from the rest: what the look lacks is not drawn here.
    let cover_rect = slot(SongPiece::Cover);
    let info_rect = slot(SongPiece::Words);

    let Some(now) = now else {
        let mut used = Rect::NOTHING;
        if let Some(cover_rect) = cover_rect {
            super::widgets::paint_cover(ui, &palette, None, cover_rect, 6.0, Icon::Music, None);
            used = cover_rect;
        }
        if let Some(info_rect) = info_rect {
            let text_rect = Rect::from_min_size(
                pos2(info_rect.left(), info_rect.center().y - 17.0),
                vec2((info_rect.width() - 8.0).max(40.0), 34.0),
            );
            let mut text_ui = ui.new_child(
                UiBuilder::new()
                    .max_rect(text_rect)
                    .layout(Layout::top_down(Align::Min)),
            );
            text_ui.spacing_mut().item_spacing.y = 2.0;
            if compact {
                text_ui.set_invisible();
            }
            theme::text(
                &mut text_ui,
                gettext(app.locale, "Nothing playing"),
                theme::medium(14.0),
                palette.secondary,
            );
            theme::text(
                &mut text_ui,
                gettext(app.locale, "Pick a song, album, or playlist"),
                theme::regular(12.0),
                palette.dim,
            );
            if !compact {
                used = used.union(text_ui.min_rect().intersect(text_rect));
            }
        }
        return used;
    };

    let song = app.now_playing_item();
    let drag_sense = if song.is_some() {
        Sense::click_and_drag()
    } else {
        Sense::click()
    };
    let mut responses = Vec::new();
    let mut used = Rect::NOTHING;
    if let Some(cover_rect) = cover_rect {
        let corner = if cover_rect.width() > 80.0 { 8.0 } else { 6.0 };
        super::widgets::playing_cover(
            ui,
            &palette,
            app.backend.art(),
            "player-bar",
            app.small_art(now, cover_rect.width()),
            cover_rect,
            corner,
        );
        let cover_response = ui
            .interact(cover_rect, egui::Id::new("now-playing-cover"), drag_sense)
            .on_hover_cursor(if song.is_some() {
                egui::CursorIcon::Grab
            } else {
                egui::CursorIcon::Default
            });
        // Hovering the cover offers to dock the art large at the sidebar's
        // bottom, the way Spotify expands it (#92); once docked, the same spot
        // offers to put it back.
        let art_available = now.art_url.is_some() || now.art_small.is_some();
        let toggle_rect = Rect::from_center_size(
            pos2(cover_rect.right() - 10.0, cover_rect.top() + 10.0),
            Vec2::splat(18.0),
        );
        let offer_toggle = art_available && app.settings.sidebar_visible;
        let over_toggle = offer_toggle && ui.rect_contains_pointer(toggle_rect);
        if cover_response.clicked() && !over_toggle {
            // On a phone the song opens the Now Playing sheet, as phone players do.
            if super::phone::panes::enabled() {
                app.now_playing_sheet = true;
            } else if let Some(id) = album_page_id(now) {
                app.actions.push(Action::Open(Page::Album(id.to_owned())));
            } else if let Some(id) = &now.show_id {
                app.actions.push(Action::Open(Page::Show(id.clone())));
            }
        }
        if offer_toggle && (cover_response.hovered() || over_toggle) {
            let (icon, name, expand) = cover_toggle(app.settings.art_expanded);
            let label = gettext(app.locale, name);
            let toggle = ui.interact(
                toggle_rect,
                egui::Id::new("now-playing-art-expand"),
                Sense::click(),
            );
            toggle.widget_info(|| {
                egui::WidgetInfo::labeled(egui::WidgetType::Button, ui.is_enabled(), label.as_ref())
            });
            ui.painter().circle_filled(
                toggle_rect.center(),
                9.0,
                palette.panel.gamma_multiply(0.9),
            );
            icon.image(palette.text, 12.0).paint_at(
                ui,
                Rect::from_center_size(toggle_rect.center(), Vec2::splat(12.0)),
            );
            if toggle.on_hover_text(label.as_ref()).clicked() {
                app.settings.art_expanded = expand;
                app.actions.push(Action::SettingsChanged);
            }
        }
        responses.push(cover_response);
        used = cover_rect;
    }

    if let Some(info_rect) = info_rect {
        // A computer's bar: where the song plays from and its album too, as
        // they fit (round 181). The stacked bar keeps its two lines.
        // The same name twice says nothing new: playing from the episode's
        // own show leaves the playing-from line out (the show stands under
        // the title), and playing from the song's own album leaves the album
        // line out.
        let from = (look.scaled && app.settings.player_bar_from)
            .then(|| app.playing_from())
            .flatten()
            .filter(|from| !names_its_show(from, now));
        let album = (look.scaled
            && app.settings.player_bar_album
            && !now.is_episode
            && !now.album_name.is_empty()
            && !from.as_ref().is_some_and(|from| names_its_album(from, now)))
        .then_some(now.album_name.as_str());
        let from_words = from.as_ref().map(|from| from_words(app.locale, &from.name));
        let sizes = words_sizes(ui, now, from_words.as_ref(), album);
        let plan = if look.scaled {
            words_plan(&sizes, info_rect.size())
        } else {
            WordsPlan {
                from: LineAt::Off,
                album: LineAt::Off,
            }
        };
        // Centred up and down in their room; in a computer's bar the
        // title's ink, not the room its first letter leaves, starts the
        // gap from the cover, at any scaling.
        let lead = if look.scaled {
            ink_lead(ui, &now.title, &theme::medium(14.0))
        } else {
            0.0
        };
        let block = if look.scaled {
            Rect::from_center_size(
                info_rect.center(),
                vec2(
                    info_rect.width(),
                    plan.height(&sizes).min(info_rect.height()),
                ),
            )
            .translate(vec2(-lead, 0.0))
        } else {
            info_rect
        };
        let mut text_ui = ui.new_child(
            UiBuilder::new()
                .max_rect(block)
                .layout(Layout::top_down(Align::Min)),
        );
        text_ui.set_clip_rect(info_rect.with_min_x(info_rect.left() - lead).intersect(ui.clip_rect()));
        text_ui.spacing_mut().item_spacing.y = LINE_GAP;
        if look.scaled {
            // Each line as tall as its words, as `words_plan` measured them,
            // not a control's least height.
            text_ui.spacing_mut().interact_size.y = 0.0;
        }
        if compact {
            text_ui.set_invisible();
        }
        // Where it plays from opens there, as the queue's line does.
        let from_line = |app: &mut App, ui: &mut egui::Ui| {
            if let (Some(from), Some(words)) = (&from, &from_words)
                && from_words_line(ui, &palette, words, from.page.is_some())
                && let Some(page) = &from.page
            {
                app.actions.push(Action::Open(page.clone()));
            }
        };
        if plan.from == LineAt::Own {
            from_line(app, &mut text_ui);
            text_ui.add_space(FROM_GAP - LINE_GAP);
        }
        let title_response = if plan.from == LineAt::Beside {
            text_ui
                .horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = GROUP_GAP;
                    let title =
                        theme::link(ui, &now.title, theme::medium(14.0), palette.text)
                            .interact(drag_sense);
                    from_line(app, ui);
                    title
                })
                .inner
        } else {
            theme::link(&mut text_ui, &now.title, theme::medium(14.0), palette.text)
                .interact(drag_sense)
        };
        let mut title_response = title_response;
        if app.settings.keep_show_as_of
            && let Some(at) = now
                .id
                .as_deref()
                .and_then(|id| app.kept.track_read_at(id))
                .and_then(|at| jiff::Timestamp::from_second(at).ok())
        {
            let date = at
                .to_zoned(jiff::tz::TimeZone::system())
                .strftime("%Y-%m-%d")
                .to_string();
            title_response = title_response.on_hover_text(
                // Translators: Hovering the song in the player bar. {date} is when its kept details were read.
                gettext(app.locale, "Details as of {date}").replace("{date}", &date),
            );
        }
        if title_response.clicked() {
            if super::phone::panes::enabled() {
                app.now_playing_sheet = true;
            } else if let Some(id) = album_page_id(now) {
                app.actions.push(Action::Open(Page::Album(id.to_owned())));
            } else if let Some(id) = &now.show_id {
                app.actions.push(Action::Open(Page::Show(id.clone())));
            }
        }
        responses.push(title_response);
        // The album opens as the title does.
        // An album without a page of its own (a local file's) is words, not
        // a link, as an artist without one is.
        let album_link = |app: &mut App, ui: &mut egui::Ui| {
            let album_id = album_page_id(now);
            let response = if album_id.is_some() {
                theme::link(ui, &now.album_name, theme::regular(12.0), palette.secondary)
            } else {
                theme::text(ui, &now.album_name, theme::regular(12.0), palette.secondary)
            }
            .interact(drag_sense);
            if response.clicked()
                && let Some(id) = album_id
            {
                app.actions.push(Action::Open(Page::Album(id.to_owned())));
            }
            response
        };
        if plan.album == LineAt::Own {
            let response = album_link(app, &mut text_ui);
            responses.push(response);
        }
        text_ui.horizontal_top(|ui| {
            if now.artists.is_empty() {
                let response =
                    theme::link(ui, &now.subtitle, theme::regular(12.0), palette.secondary)
                        .interact(drag_sense);
                if response.clicked()
                    && let Some(id) = &now.show_id
                {
                    app.actions.push(Action::Open(Page::Show(id.clone())));
                }
                responses.push(response);
            } else {
                ui.spacing_mut().item_spacing.x = 0.0;
                for (index, artist) in now.artists.iter().enumerate() {
                    if index > 0 {
                        theme::text(ui, ", ", theme::regular(12.0), palette.secondary);
                    }
                    let response = if artist.id.is_some() {
                        theme::link(ui, &artist.name, theme::regular(12.0), palette.secondary)
                    } else {
                        theme::text(ui, &artist.name, theme::regular(12.0), palette.secondary)
                    }
                    .interact(drag_sense);
                    if response.clicked()
                        && let Some(id) = &artist.id
                    {
                        app.actions.push(Action::Open(Page::Artist(id.clone())));
                    }
                    responses.push(response);
                }
            }
            if plan.album == LineAt::Beside {
                ui.spacing_mut().item_spacing.x = 0.0;
                theme::text(ui, DOT, theme::regular(12.0), palette.secondary);
                let response = album_link(app, ui);
                responses.push(response);
            }
        });
        if !compact {
            used = used.union(text_ui.min_rect().intersect(info_rect));
        }
    }

    if responses
        .iter()
        .any(|response| response.drag_started_by(egui::PointerButton::Primary))
        && let Some(item) = &song
    {
        egui::DragAndDrop::set_payload(
            ui.ctx(),
            DragTrack {
                title: item.shown_name().into_owned(),
                image: app.item_image(item, 64),
                items: vec![item.clone()],
                from: None,
                source_playlist: None,
            },
        );
    }

    // The playing thing answers the same right-click menu as a table row,
    // from the cover or the words.
    if let Some(item) = &song {
        let context = app.editable_context_playlist();
        for response in &responses {
            egui::Popup::context_menu(response)
                .frame(super::widgets::menu_frame(&palette))
                .show(|ui| super::widgets::item_menu(ui, app, item, context.as_ref(), None));
        }
    }

    // A podcast's episode has no heart and goes in no checklist; its slots
    // stay, so the cover keeps its place.
    if !now.is_episode {
        if let Some(heart_rect) = slot(SongPiece::Heart) {
            heart(app, ui, now, song.as_ref(), heart_rect, look.heart.1);
            used = used.union(heart_rect);
        }
        // Only a Spotify song goes in a playlist, as an album's songs do:
        // a local file or another kind of uri keeps the slot empty.
        if let Some(add_rect) = slot(SongPiece::Add) {
            if addable(&now.uri, song.as_ref()) {
                add_button(app, ui, now, song.as_ref(), add_rect);
                used = used.union(add_rect);
            } else {
                close_checklist(ui, ADD_POPUP_ID);
            }
        }
    }
    used
}

/// Between the artists and the album beside them.
const DOT: &str = " · ";

/// The queue's "Now playing from" line for where the song plays from,
/// `name`: the words before the name, the name, and the words after.
fn from_words(locale: crate::i18n::Locale, name: &str) -> [String; 3] {
    let template = gettext(locale, "Now playing from {name}");
    let (before, after) = template.split_once("{name}").unwrap_or((&template, ""));
    [before.to_string(), name.to_string(), after.to_string()]
}

/// The fonts of [`from_words`]'s three pieces: the name stands out.
fn from_fonts() -> [egui::FontId; 3] {
    [theme::regular(12.0), theme::medium(12.0), theme::regular(12.0)]
}

/// Draws where the song plays from on one line, the name `linked` to its
/// page; a long name is cut short with …, leaving the words after it room.
/// Whether the name was clicked.
fn from_words_line(
    ui: &mut egui::Ui,
    palette: &theme::Palette,
    words: &[String; 3],
    linked: bool,
) -> bool {
    let fonts = from_fonts();
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        theme::text(ui, &words[0], fonts[0].clone(), palette.secondary);
        let after = ui
            .painter()
            .layout_no_wrap(words[2].clone(), fonts[2].clone(), palette.secondary)
            .size()
            .x;
        let clicked = ui
            .scope(|ui| {
                ui.set_max_width((ui.available_width() - after).max(0.0));
                if linked {
                    theme::link(ui, &words[1], fonts[1].clone(), palette.secondary).clicked()
                } else {
                    theme::text(ui, &words[1], fonts[1].clone(), palette.secondary);
                    false
                }
            })
            .inner;
        theme::text(ui, &words[2], fonts[2].clone(), palette.secondary);
        clicked
    })
    .inner
}

/// What the song's lines measure whole: see [`WordsSizes`].
fn words_sizes(
    ui: &egui::Ui,
    now: &NowPlaying,
    from: Option<&[String; 3]>,
    album: Option<&str>,
) -> WordsSizes {
    let measure = |text: &str, font: egui::FontId| {
        ui.painter()
            .layout_no_wrap(text.to_string(), font, Color32::WHITE)
            .size()
    };
    let small = || theme::regular(12.0);
    let artists = if now.artists.is_empty() {
        now.subtitle.clone()
    } else {
        now.artists
            .iter()
            .map(|artist| artist.name.as_str())
            .collect::<Vec<_>>()
            .join(", ")
    };
    WordsSizes {
        title: measure(&now.title, theme::medium(14.0)),
        from: from.map(|words| {
            words
                .iter()
                .zip(from_fonts())
                .map(|(text, font)| measure(text, font))
                .fold(Vec2::ZERO, |sum, size| vec2(sum.x + size.x, sum.y.max(size.y)))
        }),
        album: album.map(|album| measure(album, small())),
        artists: measure(&artists, small()),
        dot: measure(DOT, small()).x,
    }
}

/// Where one of the song's optional lines stands in a computer's bar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum LineAt {
    /// Left out: switched off in Settings, nothing to say, or no room.
    Off,
    /// On a line of its own: where it plays from over the title, the album
    /// under it.
    Own,
    /// Beside another line: where it plays from beside the title, the
    /// album after the artists.
    Beside,
}

/// Which of the song's optional lines show beside the cover, and where.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct WordsPlan {
    pub(crate) from: LineAt,
    pub(crate) album: LineAt,
}

/// What each of the song's lines measures, laid out whole on one line:
/// the title, where it plays from, the album and the artists.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct WordsSizes {
    pub(crate) title: Vec2,
    pub(crate) from: Option<Vec2>,
    pub(crate) album: Option<Vec2>,
    pub(crate) artists: Vec2,
    /// The " · " between the artists and the album beside them.
    pub(crate) dot: f32,
}

impl WordsPlan {
    /// How tall the lines stand, as planned with `sizes`.
    pub(crate) fn height(self, sizes: &WordsSizes) -> f32 {
        let mut height = sizes.title.y + LINE_GAP + sizes.artists.y;
        if let (LineAt::Own, Some(from)) = (self.from, sizes.from) {
            height += from.y + FROM_GAP;
        }
        if let (LineAt::Own, Some(album)) = (self.album, sizes.album) {
            height += album.y + LINE_GAP;
        }
        height
    }

    /// Whether what stands beside another line fits whole across `width`.
    fn fits_across(self, sizes: &WordsSizes, width: f32) -> bool {
        let from = match (self.from, sizes.from) {
            (LineAt::Beside, Some(from)) => sizes.title.x + GROUP_GAP + from.x <= width,
            (LineAt::Beside, None) => false,
            _ => true,
        };
        let album = match (self.album, sizes.album) {
            (LineAt::Beside, Some(album)) => sizes.artists.x + sizes.dot + album.x <= width,
            (LineAt::Beside, None) => false,
            _ => true,
        };
        from && album
    }
}

/// The song's album page, when it has one: a local file's album id is
/// empty, and opening it would ask Spotify for nothing.
fn album_page_id(now: &NowPlaying) -> Option<&str> {
    now.album_id.as_deref().filter(|id| !id.is_empty())
}

/// Whether it plays from the song's own album.
fn names_its_album(from: &crate::model::PlayingFrom, now: &NowPlaying) -> bool {
    matches!(&from.page, Some(Page::Album(id)) if album_page_id(now) == Some(id.as_str()))
}

/// Whether it plays from the episode's own show.
fn names_its_show(from: &crate::model::PlayingFrom, now: &NowPlaying) -> bool {
    matches!(&from.page, Some(Page::Show(id))
        if now.show_id.as_deref().is_some_and(|show| !show.is_empty() && show == id))
}

/// How the song's lines stand in `room` beside the cover (round 181): where
/// it plays from on top alone, then the title, the album and the artists
/// close together. Where the bar is too short for that, where it plays from
/// and then the album move beside the title and the artists while they fit
/// whole across; where they don't, where it plays from goes first, then the
/// album. The title and the artists always stay. A line left out by its
/// setting, or with nothing to say, stays out.
pub(crate) fn words_plan(sizes: &WordsSizes, room: Vec2) -> WordsPlan {
    use LineAt::{Beside, Off, Own};
    let from = sizes.from.is_some();
    let album = sizes.album.is_some();
    let choices = [
        (Own, Own),
        (Beside, Own),
        (Own, Beside),
        (Beside, Beside),
        (Off, Own),
        (Off, Beside),
        (Off, Off),
    ];
    choices
        .into_iter()
        .map(|(from_at, album_at)| WordsPlan {
            from: if from { from_at } else { Off },
            album: if album { album_at } else { Off },
        })
        .find(|plan| plan.height(sizes) <= room.y + 0.01 && plan.fits_across(sizes, room.x))
        .unwrap_or(WordsPlan {
            from: Off,
            album: Off,
        })
}

/// Whether the add button stands for the song `uri` names: a Spotify song,
/// not a local file, an episode or an empty uri.
fn addable(uri: &str, song: Option<&crate::api::models::PlayableItem>) -> bool {
    util::uri_kind(uri) == Some("track")
        && !matches!(song, Some(crate::api::models::PlayableItem::Track(track)) if track.is_local)
}

/// The add button (round 177): the checklist of Liked Songs and the
/// playlists for the playing song, liked or not, as the heart opens for a
/// liked one.
fn add_button(
    app: &mut App,
    ui: &mut egui::Ui,
    now: &NowPlaying,
    song: Option<&crate::api::models::PlayableItem>,
    rect: Rect,
) {
    let palette = app.palette;
    // Translators: Button beside the heart in the player bar: opens the list of Liked Songs and your playlists, to add the playing song to them.
    let tooltip = gettext(app.locale, "Add this song to a playlist");
    let mut cell = ui.new_child(
        UiBuilder::new()
            .max_rect(rect)
            .layout(Layout::centered_and_justified(egui::Direction::LeftToRight)),
    );
    if song.is_none() {
        cell.disable();
    }
    let response = slot_icon_button(
        &mut cell,
        rect,
        Icon::CirclePlus,
        ADD_ICON,
        (palette.secondary, palette.text),
        &tooltip,
    );
    match song {
        Some(item) => {
            let saved = app.is_saved(&now.uri).unwrap_or(false);
            playlist_checklist(app, ui, &response, now, item, saved, ADD_POPUP_ID);
        }
        None => egui::Popup::close_id(ui.ctx(), egui::Id::new(ADD_POPUP_ID)),
    }
}

/// The heart beside the playing song, in `heart_rect`: a song not yet
/// liked is liked at once; a liked one opens the checklist of Liked Songs
/// and the playlists.
pub(super) fn heart(
    app: &mut App,
    ui: &mut egui::Ui,
    now: &NowPlaying,
    song: Option<&crate::api::models::PlayableItem>,
    heart_rect: Rect,
    icon_size: f32,
) {
    let palette = app.palette;
    let saved = app.is_saved(&now.uri).unwrap_or(false);
    // A liked heart stays green under the pointer, like shuffle.
    let (icon, color, hover, tooltip) = if saved {
        (
            Icon::HeartFilled,
            palette.accent,
            palette.accent_hover,
            gettext(app.locale, "Add to playlist"),
        )
    } else {
        (
            Icon::Heart,
            palette.secondary,
            palette.text,
            gettext(app.locale, "Save to Liked Songs"),
        )
    };
    let mut heart_ui = ui.new_child(
        UiBuilder::new()
            .max_rect(heart_rect)
            .layout(Layout::centered_and_justified(egui::Direction::LeftToRight)),
    );
    let response = slot_icon_button(
        &mut heart_ui,
        heart_rect,
        icon,
        icon_size,
        (color, hover),
        &tooltip,
    );
    // A liked song's heart opens a checklist of Liked Songs and the
    // playlists, as Spotify's phone app does. The first click on a song not
    // yet liked still likes it at once (#792).
    match song.filter(|_| saved) {
        None => {
            close_checklist(ui, LIKED_POPUP_ID);
            if response.clicked() {
                app.actions.push(Action::ToggleSaved(now.uri.clone()));
            }
        }
        Some(item) => playlist_checklist(app, ui, &response, now, item, true, LIKED_POPUP_ID),
    }
}

/// An icon button in its slot `rect`: as wide as its padding asks, where
/// the slot gives that, or else the slot itself, so a computer's bar's heart
/// and add button stand on the bar's scale without their presses meeting.
fn slot_icon_button(
    ui: &mut egui::Ui,
    rect: Rect,
    icon: Icon,
    size: f32,
    (color, hover): (Color32, Color32),
    tooltip: &str,
) -> egui::Response {
    if rect.width() + 0.01 < size + theme::ICON_BUTTON_PAD {
        theme::icon_button_in(ui, rect, icon, size, color, hover, tooltip)
    } else {
        theme::icon_button(ui, icon, size, color, hover, tooltip)
    }
}

/// Closes the checklist `popup` names and drops what it held.
fn close_checklist(ui: &mut egui::Ui, popup: &str) {
    let popup_id = egui::Id::new(popup);
    egui::Popup::close_id(ui.ctx(), popup_id);
    ui.data_mut(|data| {
        data.remove::<String>(popup_id.with("query"));
        data.remove::<PlaylistChecks>(popup_id.with("checks"));
    });
}

/// The checklist of Liked Songs and the playlists for the playing song,
/// opened from `response`, with Liked Songs checked as `saved` says: checks
/// change nothing until Done, and a click outside drops them.
fn playlist_checklist(
    app: &mut App,
    ui: &mut egui::Ui,
    response: &egui::Response,
    now: &NowPlaying,
    item: &crate::api::models::PlayableItem,
    saved: bool,
    popup: &str,
) {
    let palette = app.palette;
    let popup_id = egui::Id::new(popup);
    let query_id = popup_id.with("query");
    let checks_id = popup_id.with("checks");
    let shown = egui::Popup::menu(response)
        .id(popup_id)
        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
        .frame(super::widgets::menu_frame(&palette))
        .show(|ui| {
            let stored = ui.data(|data| data.get_temp::<String>(query_id));
            let fresh = stored.is_none();
            let mut query = stored.unwrap_or_default();
            let mut checks = ui
                .data(|data| data.get_temp::<PlaylistChecks>(checks_id))
                .filter(|checks| checks.uri == item.uri())
                .unwrap_or_else(|| PlaylistChecks::new(app, item, saved));
            let before = app.actions.len();
            let field = super::widgets::playlist_picker(
                ui,
                app,
                std::slice::from_ref(item),
                &mut query,
                Some(&mut checks),
            );
            if fresh {
                field.request_focus();
            }
            super::widgets::menu_separator(ui, &palette);
            let done = ui
                .with_layout(Layout::right_to_left(Align::Center), |ui| {
                    theme::pill_button(ui, &palette, &gettext(app.locale, "Done"), true)
                })
                .inner
                .clicked();
            if done {
                // Against the like as it stands now, and only where the
                // check changed since the checklist opened.
                let saved_now = app.is_saved(&now.uri).unwrap_or(false);
                if let Some(change) = checks.saved_change(&now.uri, saved_now) {
                    app.actions.push(change);
                }
                let changes = checks.changes(app, item);
                app.actions.extend(changes);
            }
            ui.data_mut(|data| {
                data.insert_temp(query_id, query);
                data.insert_temp(checks_id, checks);
            });
            // Done or New playlist closes it.
            if done || app.actions.len() > before {
                ui.close();
            }
        });
    if shown.is_none() {
        ui.data_mut(|data| {
            data.remove::<String>(query_id);
            data.remove::<PlaylistChecks>(checks_id);
        });
    }
}

/// The play buttons' widths: tiles, the play tile larger.
const TRANSPORT_WIDTHS: [f32; 5] = [TILE, TILE, MAIN_TILE, TILE, TILE];
const TRANSPORT_GAP: f32 = GAP;
/// A tile's side in the bar, and the play tile's.
const TILE: f32 = 36.0;
const MAIN_TILE: f32 = 46.0;
/// The gap between the bar's parts: the play buttons, the song, the seek
/// bar and the volume, a group apart on the bar's scale (round 181).
const PART_GAP: f32 = GROUP_GAP;
/// The song's room on a computer's bar, the least and the most.
const SONG_WIDTHS: (f32, f32) = (188.0, 360.0);
/// The song's least room before round 177, the cover and the heart, which
/// [`SONG_WIDTHS`] were made for: the song takes what its pieces add past it.
const COVER_AND_HEART: f32 = 4.0 + 56.0 + 12.0 + 30.0;
/// A computer's volume triangle, across and up.
const VOLUME_TRIANGLE: egui::Vec2 = egui::vec2(150.0, 28.0);
/// Each volume part's room is what it draws and a gap on the bar's scale
/// before the next: a volume run is its parts' rooms but for the last gap.
/// The volume triangle's room.
const VOLUME_ROOM: f32 = VOLUME_TRIANGLE.x + GAP;
/// The volume's percent box, the number and the % beside it.
const VOLUME_BOX: f32 = 40.0;
const VOLUME_BOX_ROOM: f32 = VOLUME_BOX + GAP;
/// The number's own width, room for 100 with nothing around it.
const VOLUME_NUMBER: f32 = 26.0;
/// The mute tile, right of the volume triangle (round 177), and its gap.
/// The sleep timer's moon stands under it, in the same room (round 183).
const MUTE_ROOM: f32 = TILE + GAP;
/// The least the seek bar is given with the times beside it; narrower, the
/// volume slider gives way, then the song's words, which go over it.
const PROGRESS_LEAST: f32 = 320.0;
/// The room each time beside the seek bar takes.
const TIME_ROOM: f32 = 48.0;
/// The seek bar's least room above and below, in a computer's bar.
const PROGRESS_PAD: f32 = 12.0;
/// How far past the drawn seek bar, on either side, a press still takes.
pub(crate) const GRAB_REACH: f32 = 8.0;
/// The gap between the seek bar and each time beside it.
const TIME_GAP: f32 = GAP;
/// The least the seek bar narrows to when it takes a third of its room.
const NARROW_LEAST: f32 = 200.0;
/// The compact seek bar's top, under the song's words and the times.
const COMPACT_WORDS: f32 = 17.0;

/// How far the seek bar stands in from the top and bottom of a computer's
/// bar `height` tall: a sixth of it, so the bar keeps clear air above and
/// below the seek bar as it grows, but never less than [`PROGRESS_PAD`].
fn seek_inset(height: f32) -> f32 {
    PROGRESS_PAD.max(height * VIS_CLEAR_SHARE)
}

pub(super) fn transport_width() -> f32 {
    TRANSPORT_WIDTHS.iter().sum::<f32>() + TRANSPORT_GAP * 4.0
}

/// The Shuffle button's menu, on a right click or a long touch while the
/// menu is on in Settings: the shuffle modes, the one in use ticked, and
/// the way to Shuffle's settings (#168).
fn shuffle_menu(app: &mut App, tile: &egui::Response) {
    use crate::settings::ShuffleMode;
    let palette = app.palette;
    let locale = app.locale;
    egui::Popup::context_menu(tile)
        .id(egui::Id::new("shuffle-menu"))
        .frame(super::widgets::menu_frame(&palette))
        .show(|ui| {
            // Room for the note on other devices to wrap in.
            ui.set_max_width(260.0);
            for mode in [ShuffleMode::Spotify, ShuffleMode::Even, ShuffleMode::Custom] {
                let current = app.settings.shuffle_mode == mode;
                let label = super::settings::shuffle_mode_label(locale, mode);
                if super::widgets::menu_item(ui, &palette, current.then_some(Icon::Check), &label)
                    && !current
                {
                    app.actions.push(Action::SetShuffleMode(mode));
                }
            }
            if !app.plays_on_this_computer() {
                super::widgets::menu_separator(ui, &palette);
                super::settings::shuffle_elsewhere(ui, &palette, locale);
            }
            super::widgets::menu_separator(ui, &palette);
            // Translators: In the Shuffle button's menu: opens the Shuffle section of Settings.
            if super::widgets::menu_item(ui, &palette, None, &gettext(locale, "Shuffle settings…"))
            {
                app.actions.push(Action::OpenShuffleSettings);
            }
        });
}

/// Shuffle, previous, play or pause, next and repeat, as tiles in a row
/// centred on `centre`, `scale` times their size in the bar. Shuffle and
/// repeat are switches: pressed in while on. Returns the row's room.
pub(super) fn transport_buttons(
    app: &mut App,
    ui: &mut egui::Ui,
    now: Option<&NowPlaying>,
    centre: egui::Pos2,
    scale: f32,
) -> Rect {
    // Each tile's edges fall on whole pixels, so the gaps between them are
    // the same to the pixel at any zoom (round 181: at 80% one was a pixel
    // wider, the tiles' edges rounded each their own way).
    let pixels = ui.ctx().pixels_per_point();
    let snap = |points: f32| (points * pixels).round() / pixels;
    let widths = TRANSPORT_WIDTHS.map(|width| snap(width * scale));
    let gap = snap(TRANSPORT_GAP * scale);
    let row = widths.iter().sum::<f32>() + gap * 4.0;
    let palette = app.palette;
    let enabled = now.is_some_and(|now| now.can_control) || app.is_connected();
    let playing = now.is_some_and(|now| now.playing);
    let loading = now.is_some_and(|now| now.loading);
    let shuffle = now.map_or_else(|| app.playing_context_shuffle(), |now| now.shuffle);
    let repeat = now.map(|now| now.repeat).unwrap_or_default();

    let start = snap(centre.x - row / 2.0);
    let mut x = start;
    let mut slot = |width: f32| {
        let rect = Rect::from_center_size(pos2(x + width / 2.0, centre.y), Vec2::splat(width));
        x += width + gap;
        rect
    };
    let centered = |ui: &mut egui::Ui, rect: Rect| {
        let mut cell = ui.new_child(
            UiBuilder::new()
                .max_rect(rect)
                .layout(Layout::centered_and_justified(egui::Direction::LeftToRight)),
        );
        if !enabled {
            cell.disable();
        }
        cell
    };
    let switch = |on: bool| {
        if on {
            theme::Tile::On
        } else {
            theme::Tile::Off
        }
    };

    let mut cell = centered(ui, slot(widths[0]));
    let shuffle_tile = theme::tile_button(
        &mut cell,
        &palette,
        Icon::Shuffle,
        widths[0],
        switch(shuffle),
        &gettext(app.locale, "Shuffle"),
    );
    if shuffle_tile.clicked() {
        app.actions.push(Action::ToggleShuffle);
    }
    if app.settings.shuffle_menu {
        shuffle_menu(app, &shuffle_tile);
    }

    let mut cell = centered(ui, slot(widths[1]));
    if theme::tile_button(
        &mut cell,
        &palette,
        Icon::SkipBackFilled,
        widths[1],
        theme::Tile::Action,
        &gettext(app.locale, "Previous"),
    )
    .clicked()
    {
        app.actions.push(Action::Previous);
    }

    let disc = slot(widths[2]);
    if loading || app.any_play_pending() {
        let mut cell = centered(ui, disc);
        theme::circle_spinner(
            &mut cell,
            36.0 * scale,
            palette.text,
            palette.window,
            &gettext(app.locale, "Loading…"),
        );
    } else {
        let mut cell = centered(ui, disc);
        if theme::tile_button(
            &mut cell,
            &palette,
            if playing {
                Icon::PauseFilled
            } else {
                Icon::PlayFilled
            },
            widths[2],
            theme::Tile::Main,
            &if playing {
                gettext(app.locale, "Pause")
            } else {
                gettext(app.locale, "Play")
            },
        )
        .clicked()
        {
            app.actions.push(Action::TogglePlay);
        }
    }

    let mut cell = centered(ui, slot(widths[3]));
    if theme::tile_button(
        &mut cell,
        &palette,
        Icon::SkipForwardFilled,
        widths[3],
        theme::Tile::Action,
        &gettext(app.locale, "Next"),
    )
    .clicked()
    {
        app.actions.push(Action::Next);
    }

    let (repeat_icon, tooltip) = match repeat {
        RepeatMode::Off => (Icon::Repeat, gettext(app.locale, "Repeat")),
        RepeatMode::Context => (Icon::Repeat, gettext(app.locale, "Repeat one")),
        RepeatMode::Track => (Icon::Repeat1, gettext(app.locale, "Repeat off")),
    };
    let mut cell = centered(ui, slot(widths[4]));
    let repeat_tile = theme::tile_button(
        &mut cell,
        &palette,
        repeat_icon,
        widths[4],
        switch(repeat != RepeatMode::Off),
        &tooltip,
    );
    // Its name says what a click does next, as before; it is a button.
    repeat_tile.widget_info(|| {
        egui::WidgetInfo::labeled(egui::WidgetType::Button, cell.is_enabled(), &tooltip)
    });
    if repeat_tile.clicked() {
        app.actions.push(Action::CycleRepeat);
    }
    Rect::from_min_size(
        pos2(start, centre.y - MAIN_TILE * scale / 2.0),
        vec2(row, MAIN_TILE * scale),
    )
}

/// The seek bar across `region`, with the times beside it, or, `compact`,
/// with the song and the times over it. As tall as `region` when drawn as
/// the song's waveform.
pub(super) fn progress(
    app: &mut App,
    ui: &mut egui::Ui,
    now: Option<&NowPlaying>,
    region: Rect,
    compact: bool,
    veil: (egui::layers::ShapeIdx, Color32),
) {
    progress_in(app, ui, now, region, compact, veil, None);
}

/// A computer's room around its seek bar.
#[derive(Clone, Copy, Debug)]
struct SeekRoom {
    /// Where a press still seeks, up and down: the seek bar's column but
    /// for the least room above and below.
    grab: Rect,
    /// The seek bar takes a third of its room, not all of it.
    narrow: bool,
    /// Where in its room the narrow seek bar stands (round 177).
    place: crate::settings::WaveformPlace,
    /// The bar's inside, which the time shown over the seek bar keeps in.
    bar: Rect,
    /// A part dropped over it has the pointer: it takes no press this
    /// frame (round 179).
    yields: bool,
    /// Where the elapsed time may start when the seek bar stands at the
    /// left: a group's gap past the song's words just left of it, and the
    /// room the time takes up to the seek bar (round 181). None stands it
    /// at the left of its own room, as before.
    after: Option<(f32, f32)>,
}

/// Where a seek bar in `region` is drawn, and where it takes the pointer.
#[derive(Clone, Copy, Debug, PartialEq)]
struct SeekFit {
    slider: Rect,
    /// None takes the pointer over the drawn bar alone, as a phone's does.
    hit: Option<Rect>,
}

/// Lays the seek bar in `region`: between the times, or, `compact`, under
/// the song's words and the times, across all of it. With `room`, a
/// computer's bar: `narrow`, it takes a third of what the times leave, kept
/// centred where the whole would be, but never under [`NARROW_LEAST`] or the
/// whole if that is less; and a press [`GRAB_REACH`] past either end of it,
/// or anywhere up and down its `grab`, still takes it.
fn seek_fit(region: Rect, compact: bool, room: Option<SeekRoom>) -> SeekFit {
    let whole = if compact {
        Rect::from_min_max(pos2(region.left(), region.top() + COMPACT_WORDS), region.max)
    } else {
        Rect::from_min_max(
            pos2(region.left() + TIME_ROOM, region.top()),
            pos2(region.right() - TIME_ROOM, region.bottom()),
        )
    };
    let Some(room) = room else {
        return SeekFit {
            slider: whole,
            hit: None,
        };
    };
    let slider = if room.narrow && !compact {
        let across = whole.width();
        let narrow = (across / 3.0).max(across.min(NARROW_LEAST)).min(across);
        let left = match room.place {
            crate::settings::WaveformPlace::Left => match room.after {
                // Just past the song's words, but within its own room.
                Some((after, lead)) => (after + lead).min(whole.right() - narrow),
                None => whole.left(),
            },
            crate::settings::WaveformPlace::Center => whole.center().x - narrow / 2.0,
            crate::settings::WaveformPlace::Right => whole.right() - narrow,
        };
        Rect::from_min_size(pos2(left, whole.top()), vec2(narrow, whole.height()))
    } else {
        whole
    };
    let top = if compact { slider.top() } else { room.grab.top() };
    let hit = if room.yields {
        Rect::NOTHING
    } else {
        Rect::from_min_max(
            pos2(slider.left() - GRAB_REACH, top.min(slider.top())),
            pos2(
                slider.right() + GRAB_REACH,
                room.grab.bottom().max(slider.bottom()),
            ),
        )
    };
    SeekFit {
        slider,
        hit: Some(hit),
    }
}

/// What a computer's seek bar drew over, and whether the veil hides the
/// visualizer around it already.
#[derive(Clone, Copy, Debug)]
struct SeekDrawn {
    used: Rect,
    veiled: bool,
}

/// [`progress`], with a computer's `room` around the seek bar when given:
/// see [`seek_fit`]. While the pointer rests over it there, a small time
/// over the seek bar says where a press would go.
#[allow(clippy::too_many_arguments)]
fn progress_in(
    app: &mut App,
    ui: &mut egui::Ui,
    now: Option<&NowPlaying>,
    region: Rect,
    compact: bool,
    veil: (egui::layers::ShapeIdx, Color32),
    room: Option<SeekRoom>,
) -> SeekDrawn {
    use crate::settings::VisWithWave;
    let palette = app.palette;
    let alongside = alongside_wave(app, now);
    let (position, duration) = now
        .map(|now| (now.position_ms, now.duration_ms))
        .unwrap_or((0, 0));
    let shown_position = match app.seek_preview {
        Some(fraction) => (fraction * duration as f32) as u32,
        None => position,
    };
    let time_color = if now.is_some() {
        palette.secondary
    } else {
        palette.dim
    };
    let font = theme::regular(11.5);
    // Left, past the song's words: the elapsed time takes as much room as
    // the song's length does, so the seek bar holds still as it counts.
    let room = room.map(|mut room| {
        if let Some((after, _)) = room.after {
            let longest = ui.painter().layout_no_wrap(
                util::format_duration_ms(duration),
                font.clone(),
                time_color,
            );
            room.after = Some((after, longest.size().x.ceil() + TIME_GAP));
        }
        room
    });
    let fit = seek_fit(region, compact, room);
    let slider_rect = fit.slider;
    let mut used = slider_rect;
    if compact {
        let words_y = region.top() + 7.0;
        let times = format!(
            "{} / {}",
            util::format_duration_ms(shown_position),
            util::format_duration_ms(duration)
        );
        let times = ui.painter().layout_no_wrap(times, font.clone(), time_color);
        let times_width = times.size().x;
        let times_at = pos2(region.right() - times_width, words_y - times.size().y / 2.0);
        used = used.union(Rect::from_min_size(times_at, times.size()));
        ui.painter().galley(times_at, times, time_color);
        if let Some(now) = now {
            let words = if now.subtitle.is_empty() {
                now.title.clone()
            } else {
                format!("{} · {}", now.title, now.subtitle)
            };
            let words_room = Rect::from_min_max(
                pos2(region.left(), region.top()),
                pos2(region.right() - times_width - 12.0, words_y + 8.0),
            );
            let drawn = ui.painter().with_clip_rect(words_room).text(
                pos2(region.left(), words_y),
                egui::Align2::LEFT_CENTER,
                words,
                font.clone(),
                palette.text,
            );
            used = used.union(drawn.intersect(words_room));
        }
    } else {
        // The times keep beside the seek bar, however wide it is, and
        // centred up and down in the bar.
        used = used.union(ui.painter().text(
            pos2(slider_rect.left() - TIME_GAP, region.center().y),
            egui::Align2::RIGHT_CENTER,
            util::format_duration_ms(shown_position),
            font.clone(),
            time_color,
        ));
        used = used.union(ui.painter().text(
            pos2(slider_rect.right() + TIME_GAP, region.center().y),
            egui::Align2::LEFT_CENTER,
            util::format_duration_ms(duration),
            font.clone(),
            time_color,
        ));
    }
    let fraction = if duration > 0 {
        position as f32 / duration as f32
    } else {
        0.0
    };
    let label = gettext(app.locale, "Playback position (%)");
    let wave = now.and_then(|now| app.seek_wave(&now.uri));
    // The thin bar stands in the middle of the seek bar's room.
    let thin = Rect::from_center_size(slider_rect.center(), vec2(slider_rect.width(), 16.0));
    let drawn = if wave.is_some() { slider_rect } else { thin };
    let mut veiled = false;
    let (event, hover) = match wave {
        Some(wave) => {
            // Over a visualizer, the seek bar keeps apart from it as chosen:
            // it fades out around the seek bar, or gives way to the seek bar
            // moving itself.
            if alongside == Some(VisWithWave::Fade) {
                ui.painter()
                    .set(veil.0, egui::Shape::mesh(fade_veil(slider_rect, veil.1)));
                veiled = true;
            }
            let live = (alongside == Some(VisWithWave::Strip))
                .then(|| app.strip_levels.clone())
                .flatten();
            // The theme's colours, whatever the cover: the song's own
            // colours come only with the mode that asks for them.
            let accent = (!app.settings.waveform_rainbow).then_some(palette.accent);
            let mut wave_ui = ui.new_child(
                UiBuilder::new()
                    .max_rect(slider_rect)
                    .layout(Layout::left_to_right(Align::Center)),
            );
            wave_slider(
                &mut wave_ui,
                &palette,
                egui::Id::new(SEEK_SLIDER_ID),
                &label,
                fraction,
                slider_rect.width(),
                slider_rect.height(),
                &wave,
                app.wave_play(),
                accent,
                live.as_deref(),
                fit.hit,
            )
        }
        None => {
            let mut slider_ui = ui.new_child(
                UiBuilder::new()
                    .max_rect(thin)
                    .layout(Layout::left_to_right(Align::Center)),
            );
            thin_slider_in(
                &mut slider_ui,
                &palette,
                egui::Id::new(SEEK_SLIDER_ID),
                &label,
                fraction,
                thin.width(),
                None,
                fit.hit,
            )
        }
    };
    match event {
        SliderEvent::Dragging(value) => app.seek_preview = Some(value),
        SliderEvent::Committed(value) => {
            app.seek_preview = None;
            if duration > 0 {
                app.actions
                    .push(Action::Seek((value * duration as f32) as u32));
            }
        }
        SliderEvent::None => {}
    }
    // After the seek bar, so the marker takes the pointer over itself and
    // the seek bar everywhere else.
    let mut marker = MarkerDrawn::default();
    if duration > 0 {
        let inside = room.map_or(ui.clip_rect(), |room| room.bar);
        marker = lyrics_marker(app, ui, slider_rect, drawn, inside, duration, &font);
    }
    // Only a computer's bar, whose seek bar takes the pointer around it,
    // says where a press would go; a phone's finger hides the spot anyway.
    // Not while a lyric line's marker has it, nor over the marker's own
    // time: the marker says its time, and one number sits there, not two.
    if let Some(room) = room
        && duration > 0
        && !marker.held
        && let Some(along) = hover
    {
        hover_time(ui, &palette, drawn, room.bar, along, duration, &font, marker.label);
    }
    SeekDrawn { used, veiled }
}

/// A small time just over the seek bar as `slider` draws it, at `along` of
/// the way across, on a rounded box of its own, kept `inside` the bar: where
/// a press would seek to. Not drawn where it would sit on `avoid`, the
/// lyrics marker's time.
#[allow(clippy::too_many_arguments)]
fn hover_time(
    ui: &egui::Ui,
    palette: &theme::Palette,
    slider: Rect,
    inside: Rect,
    along: f32,
    duration: u32,
    font: &egui::FontId,
    avoid: Option<Rect>,
) {
    let text = util::format_duration_ms((along * duration as f32) as u32);
    let galley = ui
        .painter()
        .layout_no_wrap(text, font.clone(), palette.text);
    let size = galley.size() + 2.0 * HOVER_PAD;
    let x = slider.left() + slider.width() * along;
    let mut place = Rect::from_min_size(
        pos2(x - size.x / 2.0, slider.top() - HOVER_GAP - size.y),
        size,
    );
    // Kept inside the bar, sliding along and down rather than spilling out.
    let shift = vec2(
        (inside.left() - place.left()).max(0.0) + (inside.right() - place.right()).min(0.0),
        (inside.top() - place.top()).max(0.0) + (inside.bottom() - place.bottom()).min(0.0),
    );
    place = place.translate(shift);
    if avoid.is_some_and(|avoid| avoid.intersects(place)) {
        return;
    }
    ui.painter().rect_filled(place, HOVER_RADIUS, palette.surface);
    ui.painter()
        .galley(place.min + HOVER_PAD, galley, palette.text);
}

/// The seek bar's marker for the lyrics editor's chosen line (round 185):
/// a hollow diamond on an upright in the accent's outline, unlike the play
/// head, its time over it as the line's time box shows it, and faint marks
/// for the lines above and below. Dragging it moves the line's time live,
/// short of those lines and within the song, and never seeks; letting go
/// plays from [`PLAY_BEFORE_MS`] before the new time when the setting says
/// to, a paused song staying paused. `slider` maps times across as the
/// seek bar does; `drawn` is the bar as drawn; the time keeps `inside`.
/// Says whether the pointer is on it, dragging it or just let go of it, and
/// where its time was drawn.
fn lyrics_marker(
    app: &mut App,
    ui: &mut egui::Ui,
    slider: Rect,
    drawn: Rect,
    inside: Rect,
    duration: u32,
    font: &egui::FontId,
) -> MarkerDrawn {
    let id = egui::Id::new(LYRICS_MARKER_ID);
    let Some(line) = app.lyrics_marker_line() else {
        // Gone while held (the song ended or changed, the editor closed,
        // the line went): what the drag moved is kept, as letting go would.
        ui.data_mut(|data| data.remove::<(u64, f32)>(id));
        app.keep_lyrics_drag();
        return MarkerDrawn::default();
    };
    let palette = app.palette;
    let Some(session) = app.lyrics_edit.as_ref() else {
        return MarkerDrawn::default();
    };
    let (Some(at), Some(range)) = (session.good_time(line), session.time_range(line)) else {
        return MarkerDrawn::default();
    };
    let x_of = |ms: u32| slider.left() + slider.width() * (ms.min(duration) as f32 / duration as f32);
    // The lines either side, faintly.
    for neighbour in [range.above, range.below].into_iter().flatten() {
        let x = x_of(neighbour);
        ui.painter().line_segment(
            [pos2(x, drawn.top() + 2.0), pos2(x, drawn.bottom() - 2.0)],
            Stroke::new(1.5, palette.secondary.gamma_multiply(0.55)),
        );
    }
    let x = x_of(at);
    let galley = ui.painter().layout_no_wrap(
        crate::lyrics_edit::format_time(at),
        FontId::monospace(font.size),
        palette.window,
    );
    let size = galley.size() + 2.0 * HOVER_PAD;
    let mut label = Rect::from_min_size(
        pos2(x - size.x / 2.0, drawn.top() - HOVER_GAP - size.y),
        size,
    );
    label = label.translate(vec2(
        (inside.left() - label.left()).max(0.0) + (inside.right() - label.right()).min(0.0),
        (inside.top() - label.top()).max(0.0),
    ));
    let centre = pos2(x, drawn.center().y);
    let half = MARKER_SIZE / 2.0;
    let grab = Rect::from_center_size(centre, vec2(MARKER_SIZE + 6.0, drawn.height().max(MARKER_SIZE + 6.0)))
        .union(label);
    let response = ui.interact(grab, id, Sense::click_and_drag());
    response.widget_info(|| {
        egui::WidgetInfo::labeled(
            egui::WidgetType::Slider,
            true,
            pgettext(app.locale, "lyrics edit", "Line's time"),
        )
    });
    if response.hovered() || response.dragged() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
    }
    let pointer = response.interact_pointer_pos();
    if response.drag_started() {
        let run = app
            .lyrics_edit
            .as_mut()
            .map_or(0, |session| session.begin_drag());
        // Where on the marker it was taken, so it doesn't jump there.
        let origin = ui
            .input(|input| input.pointer.press_origin())
            .or(pointer)
            .map_or(0.0, |pos| pos.x - x);
        ui.data_mut(|data| data.insert_temp(id, (run, origin)));
    }
    let held = ui.data(|data| data.get_temp::<(u64, f32)>(id));
    let mut moved_to = at;
    if (response.dragged() || response.drag_stopped())
        && let (Some((run, origin)), Some(pointer)) = (held, pointer)
    {
        let along = ((pointer.x - origin - slider.left()) / slider.width()).clamp(0.0, 1.0);
        let ms = (along as f64 * f64::from(duration)).round() as u32;
        if let Some(session) = app.lyrics_edit.as_mut()
            && let Some(to) = session.move_time(line, ms, Some(run))
        {
            moved_to = to;
            app.lyrics_edit_moved();
        }
    }
    if response.drag_stopped() {
        ui.data_mut(|data| data.remove::<(u64, f32)>(id));
        app.lyrics_edit_changed();
        if app.settings.lyrics_play_from_moved {
            let to = app
                .lyrics_edit
                .as_ref()
                .and_then(|session| session.good_time(line))
                .unwrap_or(moved_to);
            app.actions
                .push(Action::Seek(to.saturating_sub(PLAY_BEFORE_MS)));
        }
    }
    // Drawn where it now is, this frame.
    let (centre, label, galley) = if moved_to == at {
        (centre, label, galley)
    } else {
        let shift = vec2(x_of(moved_to) - x, 0.0);
        let galley = ui.painter().layout_no_wrap(
            crate::lyrics_edit::format_time(moved_to),
            FontId::monospace(font.size),
            palette.window,
        );
        (centre + shift, label.translate(shift), galley)
    };
    let accent = palette.accent;
    let active = response.hovered() || response.dragged();
    ui.painter().line_segment(
        [pos2(centre.x, drawn.top()), pos2(centre.x, drawn.bottom())],
        Stroke::new(2.0, accent),
    );
    let diamond = vec![
        centre + vec2(0.0, -half),
        centre + vec2(half, 0.0),
        centre + vec2(0.0, half),
        centre + vec2(-half, 0.0),
    ];
    ui.painter().add(egui::Shape::convex_polygon(
        diamond,
        if active { accent } else { palette.surface },
        Stroke::new(2.0, accent),
    ));
    ui.painter().rect_filled(label, HOVER_RADIUS, palette.text);
    ui.painter().rect_stroke(
        label,
        HOVER_RADIUS,
        Stroke::new(1.5, accent),
        egui::StrokeKind::Outside,
    );
    ui.painter()
        .galley(label.min + HOVER_PAD, galley, palette.window);
    MarkerDrawn {
        // The frame it is let go still belongs to the drag.
        held: active || response.drag_stopped(),
        label: Some(label),
    }
}

/// What [`lyrics_marker`] drew: whether it has the pointer, and where its
/// time stands over the seek bar.
#[derive(Default)]
struct MarkerDrawn {
    held: bool,
    label: Option<Rect>,
}

/// The seek bar's marker for a lyric line's time: its id, its size, and
/// how long before a moved line's new time letting go of it plays from.
const LYRICS_MARKER_ID: &str = "lyrics-line-marker";
const MARKER_SIZE: f32 = 12.0;
pub(crate) const PLAY_BEFORE_MS: u32 = 1_500;

/// The hover time's room around its words, how far over the seek bar it
/// stands, and how round its box is.
const HOVER_PAD: Vec2 = vec2(5.0, 2.0);
const HOVER_GAP: f32 = 4.0;
const HOVER_RADIUS: f32 = 4.0;

/// What the right of a phone's bar always holds, in points: the volume
/// slider and its tile, the device, queue and lyrics tiles, and the gaps.
const EXTRAS_WIDTH: f32 = 92.0 + 4.0 * STACKED_TILE + 4.0 * 6.0 + 4.0;
/// A tile's side in a phone's bar.
const STACKED_TILE: f32 = 30.0;

/// The volume as shown, the dragged one while dragged, and whether the
/// device takes changes to it: some remote devices, such as a phone playing
/// over Bluetooth, refuse volume changes from other apps, so theirs is shown
/// but not offered to change.
fn volume_now(app: &App, now: Option<&NowPlaying>) -> (u8, bool) {
    let volume = now
        .map(|now| now.volume_percent)
        .unwrap_or_else(|| crate::app::volume_to_percent(app.local.volume));
    let shown = match app.volume_preview {
        Some(fraction) => (fraction * 100.0).round() as u8,
        None => volume,
    };
    let adjustable = !app.soloist_waiting() && now.is_none_or(|now| now.can_set_volume);
    (shown, adjustable)
}

/// Passes a volume slider's `event` on: a drag previews, a release sets.
fn volume_event(app: &mut App, event: SliderEvent) {
    match event {
        SliderEvent::Dragging(value) => {
            app.volume_preview = Some(value);
            app.actions
                .push(Action::PreviewVolume((value * 100.0).round() as u8));
        }
        SliderEvent::Committed(value) => {
            app.volume_preview = None;
            app.actions
                .push(Action::SetVolume((value * 100.0).round() as u8));
        }
        SliderEvent::None => {}
    }
}

/// Over volume controls drawn in `rect` that the device won't let change,
/// a note saying so.
fn volume_fixed_note(
    app: &App,
    ui: &egui::Ui,
    rect: Rect,
    salt: impl std::hash::Hash + std::fmt::Debug,
) {
    ui.interact(
        rect,
        egui::Id::new(("volume-fixed", salt)),
        egui::Sense::hover(),
    )
    .on_hover_text(gettext(
        app.locale,
        "This device's volume can't be changed from Sirensong",
    ));
}

/// A phone's volume slider, when `slider`, and its mute tile, laid from the
/// right.
fn volume_controls(
    app: &mut App,
    ui: &mut egui::Ui,
    now: Option<&NowPlaying>,
    slider: bool,
    tile: f32,
) {
    let palette = app.palette;
    let (shown, adjustable) = volume_now(app, now);
    let controls = ui.add_enabled_ui(adjustable, |ui| {
        if slider {
            let label = gettext(app.locale, "Volume (%)");
            let event = thin_slider(
                ui,
                &palette,
                egui::Id::new(VOLUME_SLIDER_ID),
                &label,
                shown as f32 / 100.0,
                92.0,
                Some(0.05),
            );
            volume_event(app, event);
            ui.add_space(4.0);
        }
        // A phone's mute tile is always there, left of its slider.
        mute_tile(app, ui, shown, tile);
    });
    if !adjustable {
        volume_fixed_note(app, ui, controls.response.rect, ());
    }
}

/// A computer's volume parts in `ui`, laid from the right, so `parts`, left
/// to right, are drawn last first: the triangle, the mute tile and the
/// percent box, in the order arranged. By default the mute tile stands just
/// right of the triangle, before the percent box (round 177).
fn desktop_volume(
    app: &mut App,
    ui: &mut egui::Ui,
    now: Option<&NowPlaying>,
    parts: &[crate::settings::BarItem],
) {
    use crate::settings::BarItem;
    // The parts stand a gap apart on the bar's scale (round 181).
    ui.spacing_mut().item_spacing.x = GAP;
    let palette = app.palette;
    let (shown, adjustable) = volume_now(app, now);
    // Where the moon goes, under the mute tile (round 183).
    let mut moon = None;
    let controls = ui.add_enabled_ui(adjustable, |ui| {
        for part in parts.iter().rev() {
            match part {
                BarItem::Percent => volume_box(app, ui, shown),
                BarItem::Mute if moon_under_mute() => moon = Some(mute_stack(app, ui, shown)),
                BarItem::Mute => mute_tile(app, ui, shown, TILE),
                BarItem::Volume => {
                    let label = gettext(app.locale, "Volume (%)");
                    let event = super::widgets::volume_triangle(
                        ui,
                        &palette,
                        egui::Id::new(VOLUME_SLIDER_ID),
                        &label,
                        shown as f32 / 100.0,
                        VOLUME_TRIANGLE,
                        Some(0.05),
                        app.settings.volume_snap,
                    );
                    volume_event(app, event);
                }
                _ => {}
            }
        }
    });
    if !adjustable {
        // Each volume run its own: they may stand apart, as arranged.
        volume_fixed_note(app, ui, controls.response.rect, parts.first());
    }
    // The moon stays usable when the device keeps its volume: it is drawn
    // after the note, so over it the moon alone is hovered.
    if let Some(cell) = moon {
        let mut cell_ui = ui.new_child(
            UiBuilder::new()
                .max_rect(cell)
                .layout(Layout::top_down(Align::Center)),
        );
        sleep_tile(app, &mut cell_ui, cell.width());
        mark_moon(ui.ctx());
    }
}

/// The sleep timer's moon stands under the mute tile on a computer's bar,
/// the two one stack in the mute tile's room, centred where it stood
/// (round 183): a gap on the bar's scale between them and as much clear
/// above and below, both smaller only in a bar too short for two whole
/// tiles. The stack goes wherever the mute tile is arranged.
const STACK_GAP: f32 = GAP;
const STACK_CLEAR: f32 = GAP;

/// The stack's tiles' side in a bar `height` tall, whole points, and the
/// stack's height.
fn stack_size(height: f32) -> (f32, f32) {
    let tile = ((height - 2.0 * STACK_CLEAR - STACK_GAP) / 2.0)
        .floor()
        .clamp(0.0, TILE);
    (tile, 2.0 * tile + STACK_GAP)
}

/// The mute tile's and the moon's places in a stack in the mute tile's
/// room `column`, the bar's height: the moon under the mute tile.
fn stack_cells(column: Rect) -> (Rect, Rect) {
    let (tile, tall) = stack_size(column.height());
    let top = column.center().y - tall / 2.0;
    let x = column.center().x;
    (
        Rect::from_center_size(pos2(x, top + tile / 2.0), Vec2::splat(tile)),
        Rect::from_center_size(pos2(x, top + tall - tile / 2.0), Vec2::splat(tile)),
    )
}

/// A computer's mute tile in its room in `ui`, laid from the right, with
/// room under it for the moon, whose place it gives back.
fn mute_stack(app: &mut App, ui: &mut egui::Ui, shown: u8) -> Rect {
    let bar = ui.max_rect();
    let (_, tall) = stack_size(bar.height());
    let (_, room) = ui.allocate_space(vec2(TILE, tall));
    let (mute, moon) = stack_cells(Rect::from_x_y_ranges(room.x_range(), bar.y_range()));
    let mut cell = ui.new_child(
        UiBuilder::new()
            .max_rect(mute)
            .layout(Layout::top_down(Align::Center)),
    );
    mute_tile(app, &mut cell, shown, mute.width());
    moon
}

/// The mute tile: its icon shows the volume, lit while muted, and a click
/// mutes or puts back the volume from before.
fn mute_tile(app: &mut App, ui: &mut egui::Ui, shown: u8, tile: f32) {
    let palette = app.palette;
    let volume_icon = match shown {
        0 => Icon::VolumeX,
        1..=33 => Icon::Volume,
        34..=66 => Icon::Volume1,
        _ => Icon::Volume2,
    };
    let tip = if shown == 0 {
        gettext(app.locale, "Unmute")
    } else {
        gettext(app.locale, "Mute")
    };
    let mute = theme::tile_button(
        ui,
        &palette,
        volume_icon,
        tile,
        if shown == 0 {
            theme::Tile::On
        } else {
            theme::Tile::Off
        },
        &tip,
    );
    // Its name says what a click does, as before; it is a button.
    mute.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, ui.is_enabled(), &tip));
    if mute.clicked() {
        app.actions.push(Action::ToggleMute);
    }
}

/// The volume's percent box: it shows the volume and takes any whole
/// percent typed into it, kept on Enter or on leaving it and dropped on
/// Escape; the wheel over it moves the volume by 5 %.
fn volume_box(app: &mut App, ui: &mut egui::Ui, shown: u8) {
    let palette = app.palette;
    let id = egui::Id::new("volume-box");
    let label = gettext(app.locale, "Type a volume (%)");
    // The number and its % read as one, from the box's left: whatever its
    // digits, the number stands a gap from what is before the box, and the
    // room a shorter number leaves is at the box's right (round 181).
    let response = ui
        .allocate_ui_with_layout(
            vec2(VOLUME_BOX, ui.spacing().interact_size.y.max(20.0)),
            Layout::left_to_right(Align::Center),
            |ui| {
                ui.spacing_mut().item_spacing.x = 3.0;
                volume_number(app, ui, shown, id, &label, &palette)
            },
        )
        .inner;
    let notches = super::widgets::wheel_notches(ui, &response);
    if notches != 0 {
        let step = (notches * 5).clamp(-100, 100) as i8;
        app.actions.push(Action::VolumeBy(step));
    }
    response.on_hover_text(gettext(
        app.locale,
        "Type a volume from 0 to 100 and press Enter, or scroll over it",
    ));
}

/// The volume box's number and %, laid from the left: see [`volume_box`].
fn volume_number(
    app: &mut App,
    ui: &mut egui::Ui,
    shown: u8,
    id: egui::Id,
    label: &str,
    palette: &theme::Palette,
) -> egui::Response {
    let typing = ui.memory(|memory| memory.has_focus(id));
    let mut text = if typing {
        ui.data(|data| data.get_temp::<String>(id))
            .unwrap_or_else(|| shown.to_string())
    } else {
        shown.to_string()
    };
    // As wide as its count of digits, each as wide as the widest digit:
    // the font's digits differ in width, and the % after them would shift
    // at every step of the volume; this way only at 9 to 10 and 99 to 100.
    // Never wider than 100 is.
    let font = egui::FontId::proportional(13.0);
    let wide = (number_width(ui, &font, text.chars().count()).ceil()).clamp(8.0, VOLUME_NUMBER);
    // Its room stays put, and the % after it; the number's ink, not the
    // room its first digit leaves before it, starts a gap from the mute
    // button, at any scaling.
    let tall = ui.painter().layout_no_wrap("0".into(), font.clone(), Color32::WHITE).size().y;
    let (_, room) = ui.allocate_space(vec2(wide, tall));
    let lead = ink_lead(ui, &text, &font);
    let mut field = ui.new_child(
        UiBuilder::new()
            .max_rect(room.translate(vec2(-lead, 0.0)))
            .layout(Layout::left_to_right(Align::Center)),
    );
    let response = field.add(
        egui::TextEdit::singleline(&mut text)
            .id(id)
            .desired_width(wide)
            .margin(egui::Margin::ZERO)
            .char_limit(3)
            .horizontal_align(Align::Min)
            .font(font),
    );
    theme::text(ui, "%", theme::regular(13.0), palette.secondary);
    ui.ctx()
        .accesskit_node_builder(response.id, |node| node.set_label(label));
    if response.changed() {
        ui.data_mut(|data| data.insert_temp(id, text.clone()));
    }
    if response.lost_focus() {
        let dropped = ui.input(|input| input.key_pressed(egui::Key::Escape));
        ui.data_mut(|data| data.remove::<String>(id));
        if !dropped
            && let Some(percent) = typed_percent(&text)
            && percent != shown
        {
            app.actions.push(Action::SetVolume(percent));
        }
    }
    response
}

/// How far right of where `text` is laid in `font` its ink starts: the
/// first letter's side bearing, which the eye doesn't see as part of the
/// letter, so a gap measured to the ink comes out as meant. Text read
/// right to left, and empty text, start where they are laid.
fn ink_lead(ui: &egui::Ui, text: &str, font: &egui::FontId) -> f32 {
    if text.is_empty() || crate::bidi::is_rtl(text) {
        return 0.0;
    }
    let galley = ui.painter().layout_no_wrap(text.to_owned(), font.clone(), Color32::WHITE);
    let lead = galley.mesh_bounds.left();
    if lead.is_finite() {
        lead.clamp(0.0, font.size / 4.0)
    } else {
        0.0
    }
}

/// How wide `digits` digits stand in `font`, each as wide as its widest.
fn number_width(ui: &egui::Ui, font: &egui::FontId, digits: usize) -> f32 {
    let widest = ('0'..='9')
        .map(|digit| {
            ui.painter()
                .layout_no_wrap(digit.to_string(), font.clone(), Color32::WHITE)
                .size()
                .x
        })
        .fold(0.0, f32::max);
    widest * digits.clamp(1, 3) as f32
}

/// A whole percent typed into the volume box, 0 to 100, with or without
/// its % sign.
fn typed_percent(text: &str) -> Option<u8> {
    let number = text.trim().trim_end_matches('%').trim();
    let value: f32 = number.replace(',', ".").parse().ok()?;
    value
        .is_finite()
        .then(|| value.round().clamp(0.0, 100.0) as u8)
}

/// The devices tile: pressed in while playing elsewhere, with that device's
/// own icon.
pub(super) fn device_tile(app: &mut App, ui: &mut egui::Ui, now: Option<&NowPlaying>, tile: f32) {
    let palette = app.palette;
    let remote = now.is_some_and(|now| !now.local) && !app.targets_own_soloist();
    let icon = now
        .filter(|_| remote)
        .and_then(|now| now.device_kind.as_deref())
        .map_or(Icon::Speaker, super::devices::device_icon);
    let tip = gettext(app.locale, "Connect to a device");
    let devices = theme::tile_button(
        ui,
        &palette,
        icon,
        tile,
        if remote {
            theme::Tile::On
        } else {
            theme::Tile::Off
        },
        &tip,
    );
    devices
        .widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, ui.is_enabled(), &tip));
    ui.ctx().data_mut(|data| {
        data.insert_temp(egui::Id::new(super::devices::BUTTON_RECT_ID), devices.rect)
    });
    if devices.clicked() {
        super::devices::opened_from(ui.ctx(), super::devices::BUTTON_RECT_ID);
        app.actions.push(Action::ToggleDevicesPopup);
    }
}

/// The sleep timer's moon, lit while it runs, and its menu: a time, the
/// end of the song playing, or off. The menu's first line says when the
/// music stops.
pub(super) fn sleep_tile(app: &mut App, ui: &mut egui::Ui, tile: f32) {
    let palette = app.palette;
    let locale = app.locale;
    let status = sleep_status(app);
    let tip = status
        .clone()
        .unwrap_or_else(|| gettext(locale, "Sleep timer").to_string());
    let moon = theme::tile_button(
        ui,
        &palette,
        Icon::Moon,
        tile,
        if status.is_some() {
            theme::Tile::On
        } else {
            theme::Tile::Off
        },
        &tip,
    );
    moon.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, ui.is_enabled(), &tip));
    // A computer's opens beside the moon, away from the nearest edges:
    // above it in the player bar, below it in the top bar. A phone's opens
    // as it did.
    let mut popup = egui::Popup::menu(&moon);
    if moon_under_mute() {
        popup = popup.align(super::widgets::beside_align(moon.rect, ui.ctx().content_rect()));
    }
    popup
        .id(ui.id().with("sleep-timer"))
        .frame(super::widgets::menu_frame(&palette))
        .show(|ui| {
            if let Some(status) = &status {
                super::widgets::menu_item_enabled(ui, &palette, Some(Icon::Moon), status, false);
                super::widgets::menu_separator(ui, &palette);
            }
            for minutes in crate::sleep::MINUTES {
                let label = ngettext(
                    locale,
                    // Translators: Keep {count} exactly as written. It becomes a number of minutes, in the sleep timer's menu.
                    "{count} minute",
                    "{count} minutes",
                    minutes,
                )
                .replace("{count}", &minutes.to_string());
                if super::widgets::menu_item(ui, &palette, None, &label) {
                    app.set_sleep_minutes(minutes);
                }
            }
            let song = app.now_playing().is_some();
            if super::widgets::menu_item_enabled(
                ui,
                &palette,
                None,
                &gettext(locale, "End of this song"),
                song,
            ) {
                app.set_sleep_end_of_song();
            }
            if status.is_some()
                && super::widgets::menu_item(ui, &palette, None, &gettext(locale, "Turn off"))
            {
                app.clear_sleep_timer();
            }
        });
}

/// When the sleep timer stops the music, or `None` while it is off.
fn sleep_status(app: &App) -> Option<String> {
    let timer = app.sleep_timer();
    match timer.until()? {
        crate::sleep::Until::At(_) => {
            let minutes = timer.minutes_left(std::time::Instant::now()).unwrap_or(0);
            Some(
                ngettext(
                    app.locale,
                    // Translators: Keep {count} exactly as written. It becomes the minutes left until the sleep timer pauses the music.
                    "Stops in {count} minute",
                    "Stops in {count} minutes",
                    minutes,
                )
                .replace("{count}", &minutes.to_string()),
            )
        }
        crate::sleep::Until::SongEnds(_) => {
            Some(gettext(app.locale, "Stops after this song").to_string())
        }
    }
}

/// The buttons right of a phone's song, kept clear of `song_least`: the
/// song's least room.
fn extras(app: &mut App, ui: &mut egui::Ui, now: Option<&NowPlaying>, song_least: f32) {
    ui.spacing_mut().item_spacing.x = 6.0;
    // A phone has its own volume keys: without room for it, the slider goes
    // and the mute tile stays.
    let room = ui.max_rect().right() - song_least;
    volume_controls(app, ui, now, room >= EXTRAS_WIDTH, STACKED_TILE);
    // The moon, where the song keeps its least room.
    if ui.min_rect().left() - (STACKED_TILE + ui.spacing().item_spacing.x) >= song_least {
        sleep_tile(app, ui, STACKED_TILE);
        mark_moon(ui.ctx());
    }
    // A phone's panes, the devices among them, open from their own row of
    // icons above the bar: the devices have that one button. A narrow
    // window on a computer keeps the device tile and the panes' tiles here,
    // listening activity first, clear of the song's least room.
    if !super::phone::panes::enabled() {
        ui.add_space(4.0);
        device_tile(app, ui, now, STACKED_TILE);
        let three = ui.min_rect().left() - 3.0 * (STACKED_TILE + ui.spacing().item_spacing.x);
        super::topbar::pane_tiles(
            app,
            ui,
            STACKED_TILE,
            if three >= song_least { 3 } else { 2 },
        );
    }
}

#[cfg(test)]
mod glow_tests {
    use super::*;

    /// They draw only while chosen, heard, drawn at all and in front: a
    /// hidden window (no rate) or another window in front (a game) gets
    /// nothing, and so asks for no frames.
    #[test]
    fn the_glow_rests_while_hidden_or_behind_another_window() {
        assert!(glow_allowed(true, false, true, Some(60), true));
        assert!(glow_allowed(false, true, true, Some(0), true));
        assert!(!glow_allowed(false, false, true, Some(60), true));
        assert!(!glow_allowed(true, true, false, Some(60), true));
        assert!(!glow_allowed(true, true, true, None, true));
        assert!(!glow_allowed(true, true, true, Some(60), false));
    }

    #[test]
    fn the_glow_comes_and_goes_in_its_fade_time() {
        let mut shown = 0.0;
        for _ in 0..3 {
            shown = ease(shown, 1.0, 0.1, GLOW_FADE);
        }
        assert!((shown - 1.0).abs() < 1e-4, "{shown}");
        shown = ease(shown, 0.0, 0.2, GLOW_FADE);
        assert!(shown > 0.0 && shown < 1.0);
        shown = ease(shown, 0.0, 0.2, GLOW_FADE);
        assert_eq!(shown, 0.0);
        // A long gap between frames lands on the target, never past it.
        assert_eq!(ease(0.2, 1.0, 5.0, GLOW_FADE), 1.0);
        assert_eq!(ease(0.8, 0.0, 5.0, GLOW_FADE), 0.0);
    }

    /// Up only after the pointer has been still long enough while a song
    /// sounds; gone at once when it moves or the song stops.
    #[test]
    fn the_stage_waits_for_stillness_and_leaves_at_once() {
        assert_eq!(stage_step(0.0, STAGE_AFTER - 0.1, true, 0.1), 0.0);
        let mut shown = 0.0;
        let mut frames = 0;
        while shown < 1.0 {
            shown = stage_step(shown, STAGE_AFTER + 1.0, true, 1.0 / 60.0);
            frames += 1;
            assert!(frames < 100, "never came up");
        }
        assert!((34..=38).contains(&frames), "{frames} frames to come up");
        assert_eq!(stage_step(1.0, 0.0, true, 1.0 / 60.0), 0.0);
        assert_eq!(stage_step(1.0, STAGE_AFTER + 1.0, false, 1.0 / 60.0), 0.0);
    }

    #[test]
    fn the_bass_sits_in_the_middle_and_the_treble_at_the_ends() {
        let levels = [1.0, 0.5, 0.0];
        assert_eq!(mirrored_level(&levels, 0.0), 1.0);
        assert_eq!(mirrored_level(&levels, 0.5), 0.5);
        assert_eq!(mirrored_level(&levels, 1.0), 0.0);
        assert!((mirrored_level(&levels, 0.25) - 0.75).abs() < 1e-6);
        assert_eq!(mirrored_level(&[], 0.3), 0.0);
        assert_eq!(mirrored_level(&[0.4], 0.9), 0.4);
    }

    /// The glow keeps to its band above the bar's edge and to the bar's
    /// width, at full swing and at rest, at any scaling.
    #[test]
    fn the_horizon_keeps_to_its_band() {
        let colours = [Color32::from_rgb(200, 80, 255), Color32::from_rgb(80, 200, 255)];
        for ppp in [1.0, 1.5, 2.0] {
            for levels in [vec![1.0; 40], vec![0.0; 40], vec![2.0; 7]] {
                let bar = Rect::from_min_size(pos2(0.0, 600.0), vec2(1203.0, 96.0));
                let ctx = egui::Context::default();
                ctx.set_pixels_per_point(ppp);
                let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
                    let painter = ui.painter().with_clip_rect(Rect::EVERYTHING);
                    horizon_glow(&painter, bar, &levels, &colours, LIGHT_STRENGTH);
                });
                output.textures_delta.clear();
                let band = Rect::from_min_max(
                    pos2(bar.left(), bar.top() - HORIZON_REACH - 1.0),
                    pos2(bar.right(), bar.top() + 1.0),
                )
                .expand(1.0);
                let mut drawn = 0;
                for primitive in ctx.tessellate(output.shapes, ppp) {
                    if let egui::epaint::Primitive::Mesh(mesh) = primitive.primitive {
                        for vertex in mesh.vertices {
                            drawn += 1;
                            assert!(band.contains(vertex.pos), "{:?} outside {band:?}", vertex.pos);
                        }
                    }
                }
                assert!(drawn > 100, "nothing drawn");
            }
        }
    }

    /// Nothing sounds in a fresh app, so neither draws nor asks for frames,
    /// in front or behind.
    #[test]
    fn a_silent_app_draws_no_glow() {
        let mut app = test_app();
        app.settings.horizon_glow = true;
        app.settings.idle_stage = true;
        for focused in [true, false] {
            let ctx = egui::Context::default();
            let mut input = egui::RawInput::default();
            input
                .viewports
                .entry(egui::ViewportId::ROOT)
                .or_default()
                .focused = Some(focused);
            let mut output = ctx.run_ui(input, |ui| {
                let bar = Rect::from_min_size(pos2(0.0, 600.0), vec2(1200.0, 96.0));
                assert!(!glow(&mut app, ui, bar, None, false));
            });
            output.textures_delta.clear();
            assert!(app.glow_levels.is_none());
            assert_eq!(app.stage_shown, 0.0);
        }
    }

    pub(super) fn test_app() -> App {
        let root = std::env::temp_dir().join(format!(
            "sirensong-glow-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .expect("clock")
                .as_nanos()
        ));
        App::new(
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
        )
    }
}

#[cfg(test)]
mod vis_with_wave_tests {
    use super::*;

    /// The visualizer's box is two thirds of the bar, centred, on whole
    /// pixels, and nothing the spectrum or the wave draws at full swing,
    /// glow and caps included, leaves it, at any bar height or scaling.
    #[test]
    fn the_visualizer_keeps_to_its_box() {
        let colours = [Color32::from_rgb(200, 80, 255), Color32::from_rgb(80, 200, 255)];
        for ppp in [1.0, 1.25, 1.5, 1.75, 2.0, 3.0] {
            for height in [64.0, 72.0, 88.0, 101.0, 120.0, 160.0, 240.0] {
                let bar = Rect::from_min_size(pos2(0.0, 333.3), vec2(900.0, height));
                let inside = vis_box(bar, ppp);
                let clear = height / 6.0;
                assert!(inside.top() >= bar.top() + clear - 1e-3, "{ppp} {height}");
                assert!(inside.bottom() <= bar.bottom() - clear + 1e-3, "{ppp} {height}");
                assert!(inside.height() >= height * 2.0 / 3.0 - 2.0 / ppp);
                for edge in [inside.top(), inside.bottom()] {
                    let px = edge * ppp;
                    assert!((px - px.round()).abs() < 1e-3, "{edge} at {ppp}");
                }
                for (name, box_) in [("box", inside)] {
                    let ctx = egui::Context::default();
                    ctx.set_pixels_per_point(ppp);
                    let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
                        let painter = ui.painter().with_clip_rect(Rect::EVERYTHING);
                        let full = vec![1.0; 40];
                        spectrum(&painter, box_, &full, &full, &colours, LIGHT_STRENGTH);
                        let swing: Vec<f32> = (0..200)
                            .map(|i| if i % 2 == 0 { 1.0 } else { -1.0 })
                            .collect();
                        waveform(&painter, box_, &swing, &colours, LIGHT_STRENGTH);
                    });
                    output.textures_delta.clear();
                    let mut drawn = 0;
                    for primitive in ctx.tessellate(output.shapes, ppp) {
                        if let egui::epaint::Primitive::Mesh(mesh) = primitive.primitive {
                            for vertex in mesh.vertices {
                                drawn += 1;
                                assert!(
                                    box_.expand(1e-3).contains(vertex.pos),
                                    "{name}: {:?} outside {box_:?} at {ppp}x, bar {height}",
                                    vertex.pos
                                );
                            }
                        }
                    }
                    assert!(drawn > 100, "{name}: nothing drawn");
                }
            }
        }
    }

    #[test]
    fn the_fade_hides_the_visualizer_over_the_seek_bar_and_softly_around_it() {
        let seek = Rect::from_min_max(pos2(300.0, 80.0), pos2(700.0, 120.0));
        let fill = Color32::from_rgb(20, 22, 30);
        let mesh = fade_veil(seek, fill);
        assert_eq!(mesh.vertices.len(), 16);
        assert_eq!(mesh.indices.len(), 9 * 6);
        let at = |x: f32, y: f32| {
            mesh.vertices
                .iter()
                .find(|v| v.pos == pos2(x, y))
                .map(|v| v.color)
        };
        // Whole just past the seek bar, nothing at the far edge of the ramp.
        let near = seek.min - FADE_CLEAR;
        assert_eq!(at(near.x, near.y), Some(fill));
        let far = near - FADE_RAMP;
        assert_eq!(at(far.x, far.y), Some(Color32::TRANSPARENT));
        assert!(mesh.is_valid());
    }
}

#[cfg(test)]
mod player_bar_tint_tests {
    use super::*;
    use crate::theme::Palette;

    /// Where a computer's bar put its parts before round 179, kept as the
    /// arranged bar's reference: left as it came, it lays out the same. `rect`
    /// is its inside: the play
    /// buttons at one end, the song beside them, the seek bar in the middle with
    /// a sixth of the bar clear above and below it, and the device and volume at
    /// the other end.
    struct BarLayout {
        transport: Rect,
        song: Rect,
        /// The song's words don't fit beside its cover, so they go over the
        /// seek bar.
        compact: bool,
        progress: Rect,
        /// The seek bar's column, but for the least room above and below: a
        /// press anywhere up and down it still seeks.
        grab: Rect,
        extras: Rect,
        /// Whether the volume slider has room.
        volume: bool,
    }

    impl BarLayout {
        /// `boxed`: the volume's percent box stands beside it, and stays when the
        /// triangle gives way, as the mute tile always does.
        fn of(rect: Rect, side: crate::settings::TransportSide, boxed: bool) -> Self {
            let width = rect.width();
            let transport = transport_width();
            let boxed = if boxed { VOLUME_BOX_ROOM } else { 0.0 };
            // Each part's room has a gap past it but for the last's.
            let extras = |volume: bool| {
                MUTE_ROOM + boxed + if volume { VOLUME_ROOM } else { 0.0 } - GAP
            };
            let middle = |song: f32, volume: bool| {
                width - transport - song - extras(volume) - 3.0 * PART_GAP
            };
            // The heart, the add button and the larger cover take their room
            // past what the words had before.
            let least = SongLook::bar(rect.height(), false).least();
            let mut song = (width * 0.2).clamp(SONG_WIDTHS.0, SONG_WIDTHS.1)
                + (least - COVER_AND_HEART).max(0.0);
            let mut volume = true;
            let mut compact = false;
            if middle(song, volume) < PROGRESS_LEAST {
                volume = false;
            }
            if middle(song, volume) < PROGRESS_LEAST {
                song = SongLook::bar(rect.height(), true).least();
                compact = true;
            }
            let progress = middle(song, volume).max(0.0);
            let column = |left: f32, across: f32| {
                Rect::from_min_max(pos2(left, rect.top()), pos2(left + across, rect.bottom()))
            };
            let (transport, song, progress, extras) = match side {
                crate::settings::TransportSide::Left => {
                    let buttons = column(rect.left(), transport);
                    let song = column(buttons.right() + PART_GAP, song);
                    let progress = column(song.right() + PART_GAP, progress);
                    let extras = column(rect.right() - extras(volume), extras(volume));
                    (buttons, song, progress, extras)
                }
                crate::settings::TransportSide::Right => {
                    let song = column(rect.left(), song);
                    let progress = column(song.right() + PART_GAP, progress);
                    let buttons = column(rect.right() - transport, transport);
                    let extras = column(buttons.left() - PART_GAP - extras(volume), extras(volume));
                    (buttons, song, progress, extras)
                }
            };
            Self {
                transport,
                song,
                compact,
                progress: progress.shrink2(vec2(0.0, seek_inset(rect.height()))),
                grab: progress.shrink2(vec2(0.0, PROGRESS_PAD)),
                extras,
                volume,
            }
        }
    }


    /// Run one frame at `time` and report the bar's actual fill.
    fn frame(ctx: &egui::Context, time: f64, panel: Color32, tint: Option<Color32>) -> Color32 {
        let mut fill = Color32::PLACEHOLDER;
        let mut output = ctx.run_ui(
            egui::RawInput {
                time: Some(time),
                ..Default::default()
            },
            |ui| fill = eased_fill(ui.ctx(), panel, tint),
        );
        output.textures_delta.clear();
        fill
    }

    #[test]
    fn a_song_without_art_preserves_translucent_panel() {
        for panel in [
            Palette::dark().panel,
            Palette::light().panel,
            Color32::from_rgba_unmultiplied(80, 120, 180, 128),
        ] {
            let ctx = egui::Context::default();
            assert_eq!(frame(&ctx, 0.0, panel, None), panel);
            let art = Color32::from_rgb(200, 40, 90);
            frame(&ctx, 0.1, panel, Some(art));
            frame(&ctx, 0.6, panel, Some(art));
            assert_eq!(frame(&ctx, 0.7, panel, None).a(), panel.a());
            assert_eq!(frame(&ctx, 1.2, panel, None), panel);
        }
    }

    #[test]
    fn the_first_frame_shows_the_tint_without_fading_in() {
        let ctx = egui::Context::default();
        let panel = Palette::dark().panel;
        let art = Color32::from_rgb(200, 40, 90);
        assert_eq!(
            frame(&ctx, 0.0, panel, Some(art)),
            super::super::blend(panel, art, TINT_STRENGTH)
        );
    }

    #[test]
    fn first_art_after_an_untinted_frame_fades_in() {
        let ctx = egui::Context::default();
        let panel = Palette::dark().panel;
        let art = Color32::from_rgb(220, 140, 160);
        let target = super::super::blend(panel, art, TINT_STRENGTH);
        let fade = f64::from(TINT_FADE_SECONDS);

        assert_eq!(frame(&ctx, 0.0, panel, None), panel);
        assert_eq!(frame(&ctx, 0.1, panel, Some(art)), panel);
        let middle = frame(&ctx, 0.1 + fade / 2.0, panel, Some(art));
        assert_ne!(middle, panel);
        assert_ne!(middle, target);
        assert_eq!(frame(&ctx, 0.1 + fade, panel, Some(art)), target);
    }

    #[test]
    fn changing_songs_mid_fade_continues_from_the_visible_colour() {
        let ctx = egui::Context::default();
        let panel = Palette::dark().panel;
        let first = Color32::from_rgb(20, 40, 60);
        let second = Color32::from_rgb(220, 140, 160);
        let third = Color32::from_rgb(40, 230, 30);
        let first_fill = super::super::blend(panel, first, TINT_STRENGTH);
        let second_fill = super::super::blend(panel, second, TINT_STRENGTH);
        let third_fill = super::super::blend(panel, third, TINT_STRENGTH);
        let fade = f64::from(TINT_FADE_SECONDS);

        assert_eq!(frame(&ctx, 0.0, panel, Some(first)), first_fill);
        assert_eq!(frame(&ctx, 0.05, panel, Some(second)), first_fill);
        let middle = frame(&ctx, 0.2, panel, Some(second));
        assert_ne!(middle, first_fill);
        assert_ne!(middle, second_fill);
        assert_eq!(frame(&ctx, 0.2, panel, Some(third)), middle);
        assert_ne!(frame(&ctx, 0.2 + fade / 2.0, panel, Some(third)), middle);
        assert_eq!(frame(&ctx, 0.2 + fade, panel, Some(third)), third_fill);
    }

    #[test]
    fn a_new_session_does_not_reuse_the_previous_tint() {
        let ctx = egui::Context::default();
        let panel = Palette::dark().panel;
        let first = Color32::from_rgb(20, 40, 60);
        let second = Color32::from_rgb(220, 140, 160);
        let next_session = Color32::from_rgb(40, 230, 30);

        frame(&ctx, 0.0, panel, Some(first));
        frame(&ctx, 0.1, panel, Some(second));
        assert_ne!(
            frame(&ctx, 0.2, panel, Some(second)),
            super::super::blend(panel, second, TINT_STRENGTH)
        );

        end_tint_session(&ctx);
        assert_eq!(
            frame(&ctx, 0.21, panel, Some(next_session)),
            super::super::blend(panel, next_session, TINT_STRENGTH)
        );

        end_tint_session(&ctx);
        assert_eq!(frame(&ctx, 0.22, panel, None), panel);
    }

    /// However light or dark the cover or the theme's accent, the
    /// visualizer's colours stay in the band the theme's text reads against,
    /// and keep their hue.
    #[test]
    fn the_volume_box_takes_any_whole_percent() {
        assert_eq!(typed_percent("64"), Some(64));
        assert_eq!(typed_percent(" 37 % "), Some(37));
        assert_eq!(typed_percent("12,6"), Some(13));
        assert_eq!(typed_percent("250"), Some(100));
        assert_eq!(typed_percent("-4"), Some(0));
        assert_eq!(typed_percent(""), None);
        assert_eq!(typed_percent("loud"), None);
    }

    /// In song colours any cover's colour reads on the bar, dark or light,
    /// tinted or not, and what is drawn on it reads on the colour; a cover
    /// of greys keeps the theme.
    #[test]
    fn song_colours_stay_readable_over_any_cover() {
        use crate::theme::Palette;
        for theme in [Palette::dark(), Palette::light()] {
            let tints = [
                None,
                Some(Color32::from_rgb(200, 30, 30)),
                Some(Color32::from_rgb(20, 20, 160)),
            ];
            for tint in tints {
                let fill = tint.map_or(theme.panel, |tint| {
                    super::super::blend(theme.panel, tint, TINT_STRENGTH)
                });
                for r in (0..=255).step_by(51) {
                    for g in (0..=255).step_by(51) {
                        for b in (0..=255).step_by(51) {
                            let rgb = [r as u8, g as u8, b as u8];
                            let song = song_palette(theme, &[rgb], fill);
                            if !crate::images::has_hue(rgb) {
                                assert!(song.is_none(), "{rgb:?} is a grey");
                                continue;
                            }
                            let song = song.unwrap();
                            assert!(
                                contrast(song.accent, fill) >= SONG_CONTRAST,
                                "{rgb:?} on {fill:?}: {:?}",
                                song.accent
                            );
                            assert!(contrast(song.on_accent, song.accent) >= 4.5);
                            assert_eq!(song.text, theme.text, "only the accent is the song's");
                        }
                    }
                }
            }
        }
        // A grey first colour gives way to the cover's first with a hue.
        let song = song_palette(
            Palette::dark(),
            &[[128, 128, 128], [40, 90, 220]],
            Palette::dark().panel,
        )
        .unwrap();
        let hue = egui::ecolor::Hsva::from(song.accent).h;
        assert!((hue - egui::ecolor::Hsva::from(Color32::from_rgb(40, 90, 220)).h).abs() < 0.02);
    }

    /// The theme's waveform turns about the accent's hue, the accent's own
    /// in the middle of the scale, and rises in even steps of lightness from
    /// bass to bright, within the band the theme's text reads against; the
    /// rainbow runs from warm bass to cool treble.
    #[test]
    fn the_waveform_turns_about_the_themes_colour_in_even_steps() {
        let hue = |colour: Color32| {
            let [_, a, b] = oklab(colour);
            b.atan2(a).to_degrees()
        };
        let apart = |one: f32, other: f32| {
            let off = (one - other).rem_euclid(360.0);
            off.min(360.0 - off)
        };
        let luminance = |colour: Color32| {
            let linear = egui::Rgba::from(colour);
            0.2126 * linear.r() + 0.7152 * linear.g() + 0.0722 * linear.b()
        };
        for dark in [true, false] {
            for accent in [
                Color32::from_rgb(0x1e, 0xd7, 0x60),
                Color32::from_rgb(0x80, 0x00, 0xff),
                Color32::from_rgb(0xff, 0x96, 0x14),
            ] {
                let middle = wave_colour(Some(accent), dark, 0.5);
                assert!(
                    apart(hue(middle), hue(accent)) < 4.0,
                    "{middle:?} keeps {accent:?}'s hue in the middle"
                );
                let steps: Vec<Color32> = (0..=10)
                    .map(|step| wave_colour(Some(accent), dark, step as f32 / 10.0))
                    .collect();
                for pair in steps.windows(2) {
                    let rise = oklab(pair[1])[0] - oklab(pair[0])[0];
                    assert!(rise > 0.005 && rise < 0.03, "even steps: {rise}");
                }
                let turn = apart(hue(steps[0]), hue(steps[10]));
                assert!(turn > 60.0 && turn <= 121.0, "{accent:?} turns {turn}");
                for colour in &steps {
                    let shade = luminance(*colour);
                    if dark {
                        assert!(shade <= DARK_CEILING + 0.01, "{colour:?}: {shade}");
                    } else {
                        assert!(
                            (LIGHT_FLOOR - 0.01..=LIGHT_CEILING + 0.01).contains(&shade),
                            "{colour:?}: {shade}"
                        );
                    }
                }
            }
            let [bass, treble] = [0.0, 1.0].map(|tone| wave_colour(None, dark, tone));
            assert!(apart(hue(bass), 30.0) < 4.0, "the bass is red: {bass:?}");
            assert!(apart(hue(treble), 265.0) < 4.0, "the treble is blue: {treble:?}");
        }
        let grey = wave_colour(Some(Color32::from_gray(128)), true, 0.0);
        let [_, a, b] = oklab(grey);
        assert!(a.hypot(b) > 0.05, "a grey accent still turns: {grey:?}");
    }

    #[test]
    fn visualizer_colours_stay_behind_the_words() {
        let luminance = |colour: Color32| {
            let linear = egui::Rgba::from(colour);
            0.2126 * linear.r() + 0.7152 * linear.g() + 0.0722 * linear.b()
        };
        for base in [
            Color32::from_rgb(255, 240, 80),
            Color32::from_rgb(20, 30, 90),
            Color32::WHITE,
            Color32::BLACK,
            Color32::from_rgb(30, 215, 96),
        ] {
            let art = [[base.r(), base.g(), base.b()]];
            for (art, accent) in [(Some(&art[..]), Color32::RED), (None, base)] {
                for colour in vis_colours(art, accent, true) {
                    assert!(
                        luminance(colour) <= DARK_CEILING + 0.01,
                        "{base:?} on dark: {colour:?}"
                    );
                }
                for colour in vis_colours(art, accent, false) {
                    assert!(
                        (LIGHT_FLOOR - 0.01..=LIGHT_CEILING + 0.01).contains(&luminance(colour)),
                        "{base:?} on light: {colour:?}"
                    );
                }
            }
        }
        // A yellow cover stays yellow, only deeper.
        let low = vis_colours(Some(&[[255, 240, 80]]), Color32::RED, true)[0];
        assert!(low.r() > low.b() && low.g() > low.b(), "{low:?}");
    }

    /// With colour from album art the bars take the cover's own colours,
    /// its accent at the bass and its last colour at the treble, and a grey
    /// cover's bars stay grey. Without, they turn the theme's accent.
    #[test]
    fn visualizer_sweeps_across_the_covers_colours() {
        let art = [[200, 40, 40], [40, 200, 60], [40, 40, 200]];
        let colours = vis_colours(Some(&art), Color32::WHITE, true);
        assert_eq!(colours.len(), 3);
        let [red, green, blue] = [colours[0], colours[1], colours[2]];
        assert!(red.r() > red.g() && red.r() > red.b(), "{red:?}");
        assert!(green.g() > green.r() && green.g() > green.b(), "{green:?}");
        assert!(blue.b() > blue.r() && blue.b() > blue.g(), "{blue:?}");
        assert_eq!(swept(&colours, 0.0), red);
        assert_eq!(swept(&colours, 0.5), green);
        assert_eq!(swept(&colours, 1.0), blue);
        assert_eq!(swept(&colours[..1], 0.7), red);

        let spread = |c: Color32| c.r().max(c.g()).max(c.b()) - c.r().min(c.g()).min(c.b());
        for cover in [[150, 140, 140], [40, 20, 8]] {
            let grey = vis_colours(Some(&[cover]), Color32::RED, true)[0];
            assert!(spread(grey) < 4, "{cover:?} stays grey: {grey:?}");
        }
        // A grey accent gives the bass to the cover's hue.
        let colours = vis_colours(
            Some(&[[150, 140, 140], [200, 40, 40]]),
            Color32::WHITE,
            true,
        );
        assert!(colours[0].r() > colours[0].g() * 2, "{colours:?}");
        assert!(spread(colours[1]) < 24, "{colours:?}");

        let accent = Color32::from_rgb(30, 215, 96);
        assert_eq!(vis_colours(None, accent, true).len(), 2);
    }

    /// With both drawn, the bars take the cover's second colour and the
    /// line the cover's others; a cover of one colour turns the bars across
    /// the wheel instead, and no art leaves the accent's.
    #[test]
    fn both_draws_the_bars_in_the_covers_second_colour() {
        let accent = Color32::from_rgb(30, 215, 96);
        let red = [230, 40, 40];
        let blue = [40, 60, 230];
        let gold = [220, 170, 30];
        for dark in [true, false] {
            let (line, bars) = both_colours(Some(&[red, blue, gold]), accent, dark);
            assert_eq!(bars, vis_colours(Some(&[blue]), accent, dark));
            assert_eq!(line, vis_colours(Some(&[red, gold]), accent, dark));
            assert!(
                line.iter().all(|colour| !bars.contains(colour)),
                "the line keeps clear of the bars' colour"
            );

            let (line, bars) = both_colours(Some(&[red]), accent, dark);
            assert_eq!(line, vis_colours(Some(&[red]), accent, dark));
            assert_eq!(bars, under_line(&line, accent, dark));

            let (line, bars) = both_colours(None, accent, dark);
            assert_eq!(line, vis_colours(None, accent, dark));
            assert_eq!(bars, under_line(&line, accent, dark));
        }
    }

    /// Where the cover gives one colour, the bars take the hues across the
    /// wheel from the line's; grey turns into the accent.
    #[test]
    fn the_bars_under_the_waveform_take_other_colours() {
        use egui::ecolor::Hsva;
        let accent = Color32::from_rgb(30, 215, 96);
        for dark in [true, false] {
            let line = vis_colours(Some(&[[230, 40, 40], [40, 60, 230]]), accent, dark);
            let bars = under_line(&line, accent, dark);
            assert_eq!(bars.len(), line.len());
            for (bar, colour) in bars.iter().zip(&line) {
                let gap = (Hsva::from(*bar).h - Hsva::from(*colour).h).rem_euclid(1.0);
                assert!((0.4..0.6).contains(&gap), "{gap} apart");
            }
            let grey = vis_colours(Some(&[[128, 128, 128]]), accent, dark);
            let bars = under_line(&grey, accent, dark);
            assert!(
                Hsva::from(bars[0]).s > 0.3,
                "the accent's hue under a grey line"
            );
        }
    }

    /// A computer's bar reads, past the loop button, heart, add, cover and
    /// words, left to right, on the bar's scale; the cover's room above and
    /// below is half what it was at any height, and the bar's height stays.
    #[test]
    fn the_song_reads_heart_add_cover_words_on_the_bar_scale() {
        for height in [72.0, 112.0, 150.0, 320.0] {
            let region = Rect::from_min_size(pos2(300.0, 700.0), vec2(400.0, height));
            let look = SongLook::bar(height, false);
            let slots = song_slots(region, look, f32::INFINITY);
            let pieces = slots.iter().map(|(piece, _)| *piece).collect::<Vec<_>>();
            assert_eq!(pieces, BAR_SONG);
            for pair in slots.windows(2) {
                assert!(pair[0].1.right() < pair[1].1.left(), "{pair:?}");
            }
            let cover = slots[2].1;
            let old_gap = (height - 56.0) / 2.0;
            let above = cover.top() - region.top();
            let below = region.bottom() - cover.bottom();
            assert!((above - old_gap / 2.0).abs() < 0.01, "{height}: {above}");
            assert!((below - old_gap / 2.0).abs() < 0.01, "{height}: {below}");
            // The heart is larger than the stacked bar's, the words take the rest.
            assert!(look.heart.1 > SongLook::stacked().heart.1);
            assert!((slots[3].1.right() - region.right()).abs() < 0.01);
            // What each draws stands on the bar's scale (round 181): the
            // heart's ink from the region's left, the heart and the add
            // button a gap apart, a group's gap to the cover, a gap to the
            // words.
            let ink = |index: usize| {
                let (piece, rect) = slots[index];
                (
                    rect.left() + look.inset(piece),
                    rect.right() - look.inset(piece),
                )
            };
            assert!((ink(0).0 - region.left()).abs() < 0.01, "{height}");
            let gaps = (0..3)
                .map(|index| ink(index + 1).0 - ink(index).1)
                .collect::<Vec<_>>();
            for (gap, want) in gaps.iter().zip([GAP, GROUP_GAP, GAP]) {
                assert!((gap - want).abs() < 0.01, "{height}: {gaps:?}");
            }
            // The least is what they draw to the words, and the gap before.
            assert!((look.least() - (ink(2).1 - ink(0).0 + GAP)).abs() < 0.01);
            assert!(look.least() < region.width());
        }
        // A narrow window's bar, its words over the seek bar, keeps the old
        // cover so the seek bar keeps its room.
        let compact = SongLook::bar(150.0, true);
        assert_eq!(compact.cover, 56.0);
        assert!(compact.least() < SongLook::bar(150.0, false).least());
        // The stacked bar keeps its cover, words and heart past them.
        let region = Rect::from_min_size(pos2(0.0, 0.0), vec2(300.0, 60.0));
        let slots = song_slots(region, SongLook::stacked(), 100.0);
        let pieces = slots.iter().map(|(piece, _)| *piece).collect::<Vec<_>>();
        assert_eq!(pieces, STACKED_SONG);
        assert_eq!(slots[0].1.width(), 56.0);
        assert_eq!(slots[1].1.width(), 100.0);
        assert!(slots[2].1.left() > slots[1].1.right());
    }

    /// Round 181: beside the cover, where the song plays from alone on top,
    /// then the title, album and artists close together, from the tallest
    /// bar down to her 153.25; in the least, where it plays from and then
    /// the album move beside the title and the artists while they fit whole,
    /// where it plays from goes first, then the album; the title and the
    /// artists always stay.
    #[test]
    fn the_song_lines_stand_one_and_three_and_give_way_in_order() {
        use LineAt::{Beside, Off, Own};
        let sizes = WordsSizes {
            title: vec2(120.0, 18.0),
            from: Some(vec2(160.0, 15.0)),
            album: Some(vec2(100.0, 15.0)),
            artists: vec2(90.0, 15.0),
            dot: 8.0,
        };
        let room = |height: f32, width: f32| vec2(width, height - 2.0 * WORDS_MARGIN);
        let plan = |from, album| WordsPlan { from, album };
        let heights = crate::settings::PLAYER_BAR_HEIGHTS.1;
        let (least, most) = (*heights.start(), *heights.end());
        for height in [most, 153.25, 112.0] {
            assert_eq!(words_plan(&sizes, room(height, 400.0)), plan(Own, Own), "{height}");
        }
        let whole = plan(Own, Own).height(&sizes);
        assert!(
            (whole - (15.0 + FROM_GAP + 18.0 + LINE_GAP + 15.0 + LINE_GAP + 15.0)).abs() < 0.01
        );
        // The least bar: where it plays from beside the title, when it fits.
        assert!(whole > room(least, 400.0).y, "four lines don't fit at {least}");
        assert_eq!(words_plan(&sizes, room(least, 400.0)), plan(Beside, Own));
        // Not beside the title: on top, the album beside the artists.
        assert_eq!(words_plan(&sizes, room(least, 250.0)), plan(Own, Beside));
        // Neither beside: where it plays from goes, the album stays.
        assert_eq!(words_plan(&sizes, room(least, 150.0)), plan(Off, Own));
        // Shorter still: the album beside the artists, then out.
        assert_eq!(words_plan(&sizes, vec2(250.0, 36.0)), plan(Off, Beside));
        assert_eq!(words_plan(&sizes, vec2(150.0, 36.0)), plan(Off, Off));
        // Whatever comes, it fits.
        for height in [least, 100.0, 153.25, most] {
            for width in [60.0, 150.0, 250.0, 400.0] {
                let room = room(height, width);
                let chosen = words_plan(&sizes, room);
                assert!(chosen.height(&sizes) <= room.y + 0.01, "{height} {width}");
                assert!(chosen.fits_across(&sizes, width), "{height} {width}");
            }
        }
        // A line switched off, or with nothing to say, stays out.
        let bare = WordsSizes {
            from: None,
            album: None,
            ..sizes
        };
        assert_eq!(words_plan(&bare, room(most, 400.0)), plan(Off, Off));
        let no_from = WordsSizes { from: None, ..sizes };
        assert_eq!(words_plan(&no_from, room(least, 150.0)), plan(Off, Own));
    }

    /// The arrow over the cover docks it large, and in the same spot, once
    /// docked, points down and puts it back.
    #[test]
    fn the_cover_arrow_toggles_in_place() {
        assert!(matches!(
            cover_toggle(false),
            (Icon::ChevronUp, "Expand the cover", true)
        ));
        assert!(matches!(
            cover_toggle(true),
            (Icon::ChevronDown, "Collapse the cover", false)
        ));
    }

    /// The small waveform stands at the left, the middle or the right of its
    /// room, as chosen; full width, or over the song's words, it takes all.
    #[test]
    fn the_small_waveform_stands_where_chosen() {
        use crate::settings::WaveformPlace;
        let region = Rect::from_min_size(pos2(100.0, 20.0), vec2(1296.0, 60.0));
        let whole = region.shrink2(vec2(TIME_ROOM, 0.0));
        let at = |place: WaveformPlace, narrow: bool, compact: bool| {
            seek_fit(
                region,
                compact,
                Some(SeekRoom {
                    grab: region,
                    narrow,
                    place,
                    bar: region,
                    yields: false,
                    after: None,
                }),
            )
            .slider
        };
        let close = |a: f32, b: f32| (a - b).abs() < 0.01;
        let left = at(WaveformPlace::Left, true, false);
        assert!(
            close(left.left(), whole.left()) && close(left.width(), 400.0),
            "{left:?}"
        );
        let center = at(WaveformPlace::Center, true, false);
        assert!(close(center.center().x, whole.center().x), "{center:?}");
        let right = at(WaveformPlace::Right, true, false);
        assert!(close(right.right(), whole.right()) && close(right.width(), 400.0));
        assert_eq!(WaveformPlace::default(), WaveformPlace::Center);
        // Round 181: at the left, just past the song's words and the time
        // read before it, but never past its own room's end.
        let after = |words_end: f32| {
            seek_fit(
                region,
                false,
                Some(SeekRoom {
                    grab: region,
                    narrow: true,
                    place: WaveformPlace::Left,
                    bar: region,
                    yields: false,
                    after: Some((words_end, 40.0)),
                }),
            )
            .slider
        };
        let past = after(300.0);
        assert!(close(past.left(), 340.0) && close(past.width(), 400.0), "{past:?}");
        let far = after(5000.0);
        assert!(close(far.right(), whole.right()), "{far:?}");
        for place in [WaveformPlace::Left, WaveformPlace::Right] {
            assert_eq!(at(place, false, false), whole);
            assert_eq!(at(place, true, true).width(), region.width());
        }
    }

    /// The mute tile always has its room in a computer's bar, beside the
    /// percent box, also once the volume triangle gives way.
    #[test]
    fn the_mute_tile_keeps_its_room_beside_the_percent_box() {
        use crate::settings::TransportSide;
        for width in [1920.0, 1248.0, 960.0, 728.0] {
            let rect = Rect::from_min_size(pos2(16.0, 700.0), vec2(width, 112.0));
            let boxed = BarLayout::of(rect, TransportSide::Left, true);
            let bare = BarLayout::of(rect, TransportSide::Left, false);
            let triangle = |layout: &BarLayout| if layout.volume { VOLUME_ROOM } else { 0.0 };
            assert!(
                (boxed.extras.width() - triangle(&boxed) - MUTE_ROOM - VOLUME_BOX_ROOM + GAP)
                    .abs()
                    < 0.01,
                "{width}: {:?}",
                boxed.extras
            );
            assert!(
                (bare.extras.width() - triangle(&bare) - MUTE_ROOM + GAP).abs() < 0.01,
                "{width}: {:?}",
                bare.extras
            );
        }
    }

    /// A part dropped where it is over the seek bar is drawn after it and
    /// takes its own presses: the seek bar's reach gives way to it, and
    /// pressing its play button plays, not seeks.
    #[test]
    fn a_free_part_over_the_seek_bar_takes_its_own_presses() {
        use crate::settings::{BarItem, TransportSide, bar_default};
        let rect = Rect::from_min_size(pos2(16.0, 700.0), vec2(1248.0, 112.0));
        // No cover, so nothing is fetched to draw one.
        let mut slots = arrange::freed(&bar_default(TransportSide::Left), BarItem::Transport, 0.5);
        for slot in slots.iter_mut().filter(|slot| slot.item == BarItem::Cover) {
            slot.shown = false;
        }
        let arranged = arrange::Arranged::of(rect, &slots, true);
        let find = |kind: arrange::RunKind| {
            arranged
                .runs
                .iter()
                .find(|run| run.kind == kind)
                .expect("drawn")
        };
        let seek = find(arrange::RunKind::Seek);
        let buttons = find(arrange::RunKind::Transport);
        assert!(buttons.free && !seek.free);
        let play = buttons.rect.center();
        assert!(seek.rect.contains(play), "{:?} {play:?}", seek.rect);
        // Drawn after the seek bar, which gives way over it alone.
        let order = draw_order(&arranged);
        let at = |kind: arrange::RunKind| order.iter().position(|run| run.kind == kind);
        assert!(at(arrange::RunKind::Transport) > at(arrange::RunKind::Seek));
        assert!(seek_yields(&arranged, seek, Some(play)));
        assert!(!seek_yields(
            &arranged,
            seek,
            Some(pos2(seek.rect.right() - 2.0, play.y))
        ));
        assert!(!seek_yields(&arranged, seek, None));
        // Left as it came, nothing moves in the order and nothing gives way.
        let plain = arrange::Arranged::of(rect, &bar_default(TransportSide::Left), true);
        let kinds = draw_order(&plain)
            .iter()
            .map(|run| run.kind)
            .collect::<Vec<_>>();
        assert_eq!(
            kinds,
            [
                arrange::RunKind::Song,
                arrange::RunKind::Transport,
                arrange::RunKind::Seek,
                arrange::RunKind::Volume
            ]
        );
        let plain_seek = plain
            .runs
            .iter()
            .find(|run| run.kind == arrange::RunKind::Seek)
            .expect("drawn");
        for run in &plain.runs {
            assert!(!seek_yields(&plain, plain_seek, Some(run.rect.center())));
        }

        // A press and a release on the play button, as egui hits it.
        let mut app = super::glow_tests::test_app();
        crate::demo::populate(&mut app);
        let mut now = app.now_playing().expect("the demo plays a song");
        now.can_control = true;
        now.loading = false;
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);
        let mut actions = Vec::new();
        let mut previews = Vec::new();
        for events in [
            vec![],
            vec![egui::Event::PointerMoved(play)],
            vec![egui::Event::PointerButton {
                pos: play,
                button: egui::PointerButton::Primary,
                pressed: true,
                modifiers: egui::Modifiers::NONE,
            }],
            vec![egui::Event::PointerButton {
                pos: play,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: egui::Modifiers::NONE,
            }],
        ] {
            let mut output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(1280.0, 820.0))),
                    events,
                    ..Default::default()
                },
                |ui| {
                    let veil = (ui.painter().add(egui::Shape::Noop), Color32::BLACK);
                    draw_parts(&mut app, ui, Some(&now), &arranged, rect, veil);
                },
            );
            output.textures_delta.clear();
            actions.append(&mut app.actions);
            previews.push(app.seek_preview);
        }
        assert!(
            !actions
                .iter()
                .any(|action| matches!(action, Action::Seek(_))),
            "{actions:?}"
        );
        assert!(previews.iter().all(Option::is_none), "{previews:?}");
        assert!(
            actions
                .iter()
                .any(|action| matches!(action, Action::TogglePlay)),
            "{actions:?}"
        );
        app.backend.shutdown();
    }

    /// Left as it came, the arranged bar lays out just as the bar did
    /// before round 179, to the last bit: at either end, with and without the percent box,
    /// wide and narrow, short and tall, every part and the song's pieces
    /// where they were.
    #[test]
    fn the_arranged_bar_lays_out_as_before_by_default() {
        use crate::settings::{BarItem, TransportSide, bar_default};
        // To the last bit: a seek bar a hair narrower moves a waveform's
        // column a pixel.
        let near = |a: Rect, b: Rect| a == b;
        for side in [TransportSide::Left, TransportSide::Right] {
            for boxed in [true, false] {
                for width in [2560.0, 1920.0, 1248.0, 1000.0, 860.0, 728.0, 600.0] {
                    for height in [72.0, 112.0, 150.0] {
                        let rect = Rect::from_min_size(pos2(16.0, 700.0), vec2(width, height));
                        let old = BarLayout::of(rect, side, boxed);
                        let new = arrange::Arranged::of(rect, &bar_default(side), boxed);
                        let case = format!("{side:?} boxed {boxed} {width}x{height}");
                        assert_eq!(new.compact, old.compact, "{case}");
                        assert_eq!(new.has(BarItem::Volume), old.volume, "{case}");
                        assert_eq!(new.has(BarItem::Percent), boxed, "{case}");
                        assert_eq!(new.runs.len(), 4, "{case}");
                        assert!(new.runs.iter().all(|run| !run.free), "{case}");
                        let run = |kind: arrange::RunKind| {
                            new.runs.iter().find(|run| run.kind == kind).unwrap()
                        };
                        let song = run(arrange::RunKind::Song);
                        let seek = run(arrange::RunKind::Seek);
                        let extras = run(arrange::RunKind::Volume);
                        assert!(
                            near(run(arrange::RunKind::Transport).rect, old.transport),
                            "{case}"
                        );
                        assert!(
                            near(song.rect, old.song),
                            "{case}: {:?} {:?}",
                            song.rect,
                            old.song
                        );
                        assert!(
                            near(extras.rect, old.extras),
                            "{case}: {:?} {:?}",
                            extras.rect,
                            old.extras
                        );
                        let (progress, grab) = new.seek_rooms(seek);
                        assert!(
                            near(progress, old.progress),
                            "{case}: {progress:?} {:?}",
                            old.progress
                        );
                        assert!(near(grab, old.grab), "{case}");
                        // The song's pieces, and the volume's, in their old
                        // order and places.
                        let look = new.look(song);
                        assert_eq!(look.pieces(), &BAR_SONG[..], "{case}");
                        let before =
                            song_slots(old.song, SongLook::bar(height, old.compact), f32::INFINITY);
                        let after = song_slots(song.rect, look, f32::INFINITY);
                        assert_eq!(before.len(), after.len(), "{case}");
                        for ((was, at), (is, now)) in before.iter().zip(&after) {
                            assert_eq!(was, is, "{case}");
                            assert!(near(*at, *now), "{case}: {was:?}");
                        }
                        let mut volume = vec![BarItem::Volume, BarItem::Mute, BarItem::Percent];
                        volume.retain(|item| match item {
                            BarItem::Volume => old.volume,
                            BarItem::Percent => boxed,
                            _ => true,
                        });
                        assert_eq!(extras.items, volume, "{case}");
                    }
                }
            }
        }
    }

    /// The play buttons sit at the end she chose, beside the song, the seek
    /// bar takes the middle, and the parts never cover each other.
    #[test]
    fn the_bar_lays_its_parts_in_order_at_either_end() {
        use crate::settings::TransportSide;
        let rect = Rect::from_min_size(pos2(16.0, 700.0), vec2(1248.0, 112.0));
        let left = BarLayout::of(rect, TransportSide::Left, true);
        assert_eq!(left.transport.left(), rect.left());
        assert!(left.transport.right() < left.song.left());
        assert!(left.song.right() < left.progress.left());
        assert!(left.progress.right() < left.extras.left());
        assert_eq!(left.extras.right(), rect.right());
        assert!(left.volume && !left.compact);
        // A sixth of the bar clear above and below the seek bar.
        assert!((left.progress.height() - rect.height() * 2.0 / 3.0).abs() < 0.01);
        assert_eq!(left.grab.height(), rect.height() - 2.0 * PROGRESS_PAD);
        let right = BarLayout::of(rect, TransportSide::Right, true);
        assert_eq!(right.song.left(), rect.left());
        assert!(right.song.right() < right.progress.left());
        assert!(right.progress.right() < right.extras.left());
        assert!(right.extras.right() < right.transport.left());
        assert_eq!(right.transport.right(), rect.right());
    }

    /// A narrow window gives up the volume triangle first, keeping its
    /// percent box, then the song's words, which go over the seek bar,
    /// before the seek bar gets short.
    #[test]
    fn a_narrow_bar_gives_up_the_volume_then_the_words() {
        use crate::settings::TransportSide;
        let at = |width: f32| {
            BarLayout::of(
                Rect::from_min_size(pos2(16.0, 0.0), vec2(width, 112.0)),
                TransportSide::Left,
                true,
            )
        };
        let roomy = at(1248.0);
        assert!(roomy.volume && !roomy.compact);
        // The mute tile keeps its room beside the percent box (round 177).
        let tighter = at(1000.0);
        assert!(
            !tighter.volume && !tighter.compact,
            "{:?}",
            tighter.progress
        );
        // The narrowest window's bar, which keeps the percent box and the
        // mute tile: 188 points are left for the seek bar since round 177's
        // heart and add button.
        let tight = at(728.0);
        assert!(!tight.volume && tight.compact);
        assert!(tight.progress.width() >= 180.0, "{:?}", tight.progress);
        assert!(tight.song.right() < tight.progress.left());
    }

    /// A dragged height stays between the least and the most, and never
    /// takes more than a third of the window; a phone keeps its own.
    #[test]
    fn the_chosen_height_is_kept_within_bounds() {
        let window = vec2(1280.0, 800.0);
        assert_eq!(height_for(112.0, window), 112.0);
        assert_eq!(height_for(10.0, window), 72.0);
        assert_eq!(height_for(900.0, window), 800.0 / 3.0);
        assert_eq!(height_for(900.0, vec2(1280.0, 1200.0)), 320.0);
        assert_eq!(
            height_for(200.0, vec2(400.0, 800.0)),
            theme::PLAYER_BAR_HEIGHT + STACKED_ROW
        );
    }

    /// The seek bar keeps a sixth of the bar clear above and below it, but
    /// never less than the old room, and stays centred up and down, the
    /// times with it; a press still takes it over the old room's height.
    #[test]
    fn the_seek_bar_keeps_a_sixth_of_the_bar_clear() {
        use crate::settings::TransportSide;
        let window = vec2(1280.0, 1200.0);
        for (asked, gap) in [(72.0, 12.0), (150.0, 25.0), (900.0, 320.0 / 6.0)] {
            let height = height_for(asked, window);
            let rect = Rect::from_min_size(pos2(16.0, 0.0), vec2(1248.0, height));
            let layout = BarLayout::of(rect, TransportSide::Left, true);
            let above = layout.progress.top() - rect.top();
            let below = rect.bottom() - layout.progress.bottom();
            assert!((above - gap).abs() < 0.01, "{height}: {above} above");
            assert!((below - gap).abs() < 0.01, "{height}: {below} below");
            assert!((layout.progress.center().y - rect.center().y).abs() < 0.01);
            assert_eq!(layout.grab.top(), rect.top() + PROGRESS_PAD, "{height}");
            assert_eq!(layout.grab.bottom(), rect.bottom() - PROGRESS_PAD, "{height}");
        }
        assert_eq!(height_for(900.0, window), 320.0);
    }

    /// Unless asked for all of it, the seek bar takes a third of the room
    /// the times leave, centred where the whole would be, but never under
    /// 200 points, or all of it when that is less; a press reaches 8 points
    /// past either end and anywhere up and down the old room.
    #[test]
    fn the_seek_bar_takes_a_third_of_its_room() {
        use crate::settings::TransportSide;
        let grab_of = |region: Rect| region.expand2(vec2(0.0, 6.0));
        let room = |region: Rect, narrow: bool| SeekRoom {
            grab: grab_of(region),
            narrow,
            place: crate::settings::WaveformPlace::Center,
            bar: region.expand(40.0),
            yields: false,
            after: None,
        };
        let whole_of = |region: Rect| region.shrink2(vec2(TIME_ROOM, 0.0));
        let close = |a: f32, b: f32| (a - b).abs() < 0.01;

        // Roomy: a third, centred.
        let wide = Rect::from_min_size(pos2(100.0, 20.0), vec2(1296.0, 60.0));
        let fit = seek_fit(wide, false, Some(room(wide, true)));
        assert!(close(fit.slider.width(), 400.0), "{:?}", fit.slider);
        assert!(close(fit.slider.center().x, whole_of(wide).center().x));
        assert_eq!(fit.slider.height(), wide.height());
        let hit = fit.hit.expect("a computer's seek bar takes a room around it");
        assert!(close(hit.left(), fit.slider.left() - GRAB_REACH));
        assert!(close(hit.right(), fit.slider.right() + GRAB_REACH));
        assert_eq!(hit.top(), grab_of(wide).top());
        assert_eq!(hit.bottom(), grab_of(wide).bottom());

        // All of it, when asked.
        let full = seek_fit(wide, false, Some(room(wide, false)));
        assert_eq!(full.slider, whole_of(wide));

        // The usual window's bar: a third would be under 200 points.
        let rect = Rect::from_min_size(pos2(16.0, 700.0), vec2(1248.0, 112.0));
        let layout = BarLayout::of(rect, TransportSide::Left, true);
        let whole = whole_of(layout.progress);
        assert!(whole.width() / 3.0 < 200.0 && whole.width() > 200.0, "{whole:?}");
        let fit = seek_fit(layout.progress, false, Some(room(layout.progress, true)));
        assert!(close(fit.slider.width(), 200.0), "{:?}", fit.slider);
        assert!(close(fit.slider.center().x, whole.center().x));

        // Little room: all of it, under 200 points.
        let small = Rect::from_min_size(pos2(0.0, 0.0), vec2(250.0, 60.0));
        let fit = seek_fit(small, false, Some(room(small, true)));
        assert_eq!(fit.slider, whole_of(small));

        // With the song over it, all of it, under the words.
        let fit = seek_fit(wide, true, Some(room(wide, true)));
        assert_eq!(fit.slider.width(), wide.width());
        assert_eq!(fit.slider.top(), wide.top() + COMPACT_WORDS);
        assert_eq!(fit.hit.map(|hit| hit.top()), Some(fit.slider.top()));

        // A phone's takes the pointer over the drawn bar alone.
        assert_eq!(seek_fit(wide, false, None).hit, None);
        assert_eq!(seek_fit(wide, false, None).slider, whole_of(wide));
    }

    /// A box stands solid inside its rounded rect and fades to nothing a
    /// little past it.
    #[test]
    fn a_soft_box_fades_out_past_its_edge() {
        let rect = Rect::from_min_size(pos2(10.0, 10.0), vec2(120.0, 40.0));
        let fill = Color32::from_rgb(20, 30, 40);
        let solid = fill.gamma_multiply(BOX_ALPHA);
        // All round, and narrower on the right.
        let narrow = Rect::from_min_max(rect.min - Vec2::splat(BOX_FEATHER), rect.max + vec2(3.0, BOX_FEATHER));
        for reach in [rect.expand(BOX_FEATHER), narrow] {
            let mesh = soft_box(rect, reach, fill);
            assert!(!mesh.indices.is_empty() && mesh.indices.len().is_multiple_of(3));
            assert!(mesh.indices.iter().all(|&index| (index as usize) < mesh.vertices.len()));
            for vertex in &mesh.vertices {
                if vertex.color == Color32::TRANSPARENT {
                    assert!(!rect.contains(vertex.pos));
                    assert!(reach.expand(0.01).contains(vertex.pos), "{reach:?} {:?}", vertex.pos);
                } else {
                    assert_eq!(vertex.color, solid);
                    assert!(rect.expand(0.01).contains(vertex.pos));
                }
            }
        }
    }

    /// Boxes of groups a gap apart reach halfway across it and no further,
    /// so they never lie over each other; with room, each keeps its whole
    /// margin and fade; a group's own parts don't hold its box back.
    #[test]
    fn boxes_of_neighbouring_groups_meet_at_most() {
        let transport = Rect::from_min_size(pos2(100.0, 50.0), vec2(150.0, 40.0));
        let song = Rect::from_min_size(pos2(transport.right() + 12.0, 30.0), vec2(200.0, 80.0));
        let far = Rect::from_min_size(pos2(song.right() + 200.0, 50.0), vec2(100.0, 40.0));
        let groups = [
            (Group::Transport, transport),
            (Group::Song, song),
            (Group::Extras, far),
            (Group::Extras, far.translate(vec2(110.0, 0.0))),
        ];
        let boxes = box_rects(&groups);
        for (index, (group, solid, reach)) in boxes.iter().enumerate() {
            assert!(reach.contains_rect(*solid) && solid.contains_rect(groups[index].1));
            for (other, _, near) in &boxes[index + 1..] {
                if other != group {
                    let both = reach.intersect(*near);
                    assert!(both.width() <= 0.01 || both.height() <= 0.01, "{group:?} {other:?}");
                }
            }
        }
        let close = |a: f32, b: f32| (a - b).abs() < 0.01;
        // The middle of the gap between transport and song.
        assert!(close(boxes[0].2.right(), transport.right() + 6.0));
        assert!(close(boxes[1].2.left(), transport.right() + 6.0));
        assert!(boxes[0].1.right() < boxes[0].2.right() && boxes[0].1.right() > transport.right());
        // Elsewhere, the whole margin and fade.
        assert!(close(boxes[0].1.left(), transport.left() - BOX_MARGIN));
        assert!(close(boxes[0].2.left(), transport.left() - BOX_MARGIN - BOX_FEATHER));
        assert!(close(boxes[1].2.right(), song.right() + BOX_MARGIN + BOX_FEATHER));
        assert!(close(boxes[2].1.right(), far.right() + BOX_MARGIN));
    }
}

#[cfg(test)]
mod add_button_tests {
    use super::*;

    /// Only a Spotify song gets the add button; a local file, an episode
    /// or an empty uri leaves its slot empty.
    #[test]
    fn only_a_spotify_song_can_be_added_to_a_playlist() {
        assert!(addable("spotify:track:4uLU6hMCjMI75M1A2tKUQC", None));
        for uri in [
            "",
            "spotify:local:Artist:Album:Title:180",
            "spotify:episode:512ojhOuo1ktJprKbVcKyQ",
            "spotify:album:4aawyAB9vmqN3uQ7FjRGTy",
        ] {
            assert!(!addable(uri, None), "{uri}");
        }
    }
}
