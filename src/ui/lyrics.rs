//! The words of the playing track, in a side panel that follows the song.

use egui::{Align, Color32, Frame, Layout, Margin, Rect, Sense, UiBuilder, pos2, vec2};

use crate::app::App;
use crate::i18n::{gettext, pgettext};
use crate::model::{Action, Loadable};
use crate::theme::{self, Icon};

use super::widgets;

const LINE_SIZE: f32 = 19.0;
const LINE_GAP: f32 = 10.0;
/// Where the line being sung sits, as a fraction of the visible lyrics from
/// the top: high up, so the lines to come fill most of the view.
const SUNG_LINE_AT: f32 = 0.2;

/// How much bigger the line being sung is in full screen.
const SUNG_LINE_GROWTH: f32 = 1.15;

/// Scrolls so the middle of `line` sits `SUNG_LINE_AT` of the way down the
/// visible lyrics.
fn show_sung_line(ui: &egui::Ui, line: Rect, animation: Option<egui::style::ScrollAnimation>) {
    let above = (ui.clip_rect().height() * SUNG_LINE_AT - line.height() / 2.0).max(0.0);
    let target = Rect::from_min_max(pos2(line.left(), line.top() - above), line.max);
    match animation {
        Some(animation) => ui.scroll_to_rect_animation(target, Some(Align::Min), animation),
        None => ui.scroll_to_rect(target, Some(Align::Min)),
    }
}
/// How long a line takes to light up or fade.
const LIGHT_UP_SECONDS: f32 = 0.22;

fn blend(from: egui::Color32, to: egui::Color32, t: f32) -> egui::Color32 {
    let t = t.clamp(0.0, 1.0);
    egui::Color32::from(egui::Rgba::from(from) * (1.0 - t) + egui::Rgba::from(to) * t)
}

/// What a line `grown` times its quiet size is drawn from: the size its
/// letters are laid out at, as a multiple of the quiet size, and how far
/// that picture is then scaled. Letters are only ever drawn at the quiet
/// and the sung size. The font atlas keeps every letter at every size it
/// was asked for until it is full, so a line growing through a size of its
/// own each frame fills it with letters used once, up to a gigabyte (#954).
fn drawn_from(grown: f32) -> (f32, f32) {
    if grown < (1.0 + SUNG_LINE_GROWTH) / 2.0 {
        (1.0, grown)
    } else {
        (SUNG_LINE_GROWTH, grown / SUNG_LINE_GROWTH)
    }
}

/// `galley` drawn `scale` times as large, from the letters it already has
/// in the font atlas.
/// Where the first `sung` characters of `galley`, drawn at `pos`, lie: a
/// rectangle a row, the last ending inside the character being sung, so a
/// line painted again within them fills from its start as it's sung.
fn sung_clips(galley: &egui::Galley, pos: egui::Pos2, sung: f32) -> Vec<Rect> {
    let mut clips = Vec::new();
    let mut start = 0.0;
    for placed in &galley.rows {
        if sung <= start {
            break;
        }
        let glyphs = &placed.row.glyphs;
        let count = glyphs.len() as f32;
        let filled = (sung - start).min(count);
        let row = placed.rect().translate(pos.to_vec2());
        let right = match glyphs.get(filled as usize) {
            Some(glyph) if filled < count => {
                row.left() + glyph.pos.x + glyph.advance_width * filled.fract()
            }
            _ => row.right(),
        };
        // Letters may lean a little past their start.
        clips.push(Rect::from_min_max(
            pos2(row.left() - 2.0, row.top()),
            pos2(right, row.bottom()),
        ));
        start += count + if placed.ends_with_newline { 1.0 } else { 0.0 };
    }
    clips
}

/// How the line `index` fills as it's sung: how many characters of the
/// `shown` text have been, or `None` when it lights all at once: the fill
/// turned off, lyrics without timing, a line without words, or words
/// written right to left, whose rows aren't laid in reading order.
fn sung_part(
    app: &App,
    lyrics: &crate::lyrics::Lyrics,
    index: usize,
    shown: &str,
    position_ms: u32,
) -> Option<f32> {
    if !app.settings.lyrics_word_fill || crate::bidi::has_rtl(shown) {
        return None;
    }
    let sung = lyrics.sung_chars(index, position_ms)?;
    // Vacuum's stand-ins may be longer or shorter than the names.
    let written = lyrics.lines[index].text.chars().count().max(1) as f32;
    Some(sung * shown.chars().count() as f32 / written)
}

/// Paints `galley`, drawn at `pos`, again in `color` over its first `sung`
/// characters.
fn paint_sung(
    painter: &egui::Painter,
    pos: egui::Pos2,
    galley: &std::sync::Arc<egui::Galley>,
    sung: f32,
    color: Color32,
) {
    for clip in sung_clips(galley, pos, sung) {
        painter
            .with_clip_rect(clip.intersect(painter.clip_rect()))
            .galley_with_override_text_color(pos, galley.clone(), color);
    }
}

fn scaled(galley: std::sync::Arc<egui::Galley>, scale: f32) -> std::sync::Arc<egui::Galley> {
    if scale == 1.0 {
        return galley;
    }
    let mut shape = egui::epaint::TextShape::new(pos2(0.0, 0.0), galley, Color32::TRANSPARENT);
    shape.transform(egui::emath::TSTransform::from_scaling(scale));
    // That scales the rows and their letters, and leaves each glyph where
    // and as large as it was laid out. The emoji plugin paints its pictures
    // from the glyphs, so they go along.
    for placed in &mut std::sync::Arc::make_mut(&mut shape.galley).rows {
        for glyph in &mut std::sync::Arc::make_mut(&mut placed.row).glyphs {
            glyph.pos *= scale;
            glyph.advance_width *= scale;
            glyph.line_height *= scale;
            glyph.font_ascent *= scale;
            glyph.font_height *= scale;
            glyph.font_face_ascent *= scale;
            glyph.font_face_height *= scale;
            glyph.uv_rect.offset *= scale;
            glyph.uv_rect.size *= scale;
        }
    }
    shape.galley
}

/// How narrow and how wide the panel can be dragged; the page beside it
/// keeps [`super::PAGE_MIN_WIDTH`] of the window either way.
const PANEL_WIDTH: std::ops::RangeInclusive<f32> = 140.0..=2400.0;
/// The panel's inner width under which its buttons take the title's room.
const TITLE_MIN_WIDTH: f32 = 220.0;
/// The panel's inner width under which its top bar's buttons stand closer.
const TITLE_TIGHT_WIDTH: f32 = 300.0;

pub fn side_panel(app: &mut App, ui: &mut egui::Ui) {
    let palette = app.palette;
    let fit = super::yielding_panel(
        ui.ctx(),
        "lyrics-panel",
        PANEL_WIDTH,
        app.settings.lyrics_width,
        ui.available_width()
            - super::PAGE_MIN_WIDTH
            - super::room_for_later_panels(app, crate::settings::SidePanel::Lyrics),
    );
    let panel = super::side_panel_at(app, crate::settings::SidePanel::Lyrics)
        .resizable(true)
        .default_size(app.settings.lyrics_width)
        .size_range(fit.range.clone())
        .show_separator_line(false)
        .frame(
            Frame::new()
                .fill(palette.panel)
                .inner_margin(Margin::symmetric(12, 12)),
        );
    let response = panel.show(ui, |ui| {
        if app.lyrics_editing() {
            dropped_lrc(app, ui.ctx());
            edit_header(app, ui, true);
            ui.add_space(8.0);
            contents(app, ui);
            return;
        }
        let next_one = super::lyrics_edit::next_one_shown(app);
        let next_one_beside = ui.available_width() >= TITLE_MIN_WIDTH + NEXT_ONE_WIDTH;
        ui.horizontal(|ui| {
            let room = ui.available_width();
            if room >= TITLE_MIN_WIDTH {
                ui.add_space(4.0);
                theme::text(
                    ui,
                    gettext(app.locale, "Lyrics"),
                    theme::bold(18.0),
                    palette.text,
                );
            } else {
                ui.spacing_mut().item_spacing.x = 2.0;
            }
            // Near the narrowest, Follow takes the mark's room while it shows.
            if room >= TITLE_TIGHT_WIDTH || app.lyrics_following {
                edited_mark(app, ui);
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                // Near the narrowest the buttons stand closer, so the
                // pencil fits beside the title and Follow (the icons'
                // own padding still keeps them apart).
                if room < TITLE_TIGHT_WIDTH {
                    ui.spacing_mut().item_spacing.x = 2.0;
                }
                // A phone's pane is left by swiping, not closed.
                if !super::phone::panes::enabled()
                    && theme::icon_button(
                        ui,
                        Icon::X,
                        18.0,
                        palette.secondary,
                        palette.text,
                        &gettext(app.locale, "Close"),
                    )
                    .clicked()
                {
                    app.actions.push(Action::ToggleLyricsPanel);
                }
                if theme::icon_button(
                    ui,
                    Icon::Expand,
                    18.0,
                    palette.secondary,
                    palette.text,
                    &gettext(app.locale, "Full screen lyrics"),
                )
                .clicked()
                {
                    app.actions.push(Action::SetLyricsFullscreen(true));
                }
                if theme::icon_button(
                    ui,
                    Icon::PictureInPicture,
                    18.0,
                    palette.secondary,
                    palette.text,
                    &gettext(app.locale, "Pop out the lyrics"),
                )
                .clicked()
                {
                    app.actions.push(Action::PopOutLyrics(true));
                }
                pencil_button(app, ui);
                if next_one && next_one_beside {
                    next_one_button(app, ui);
                }
                if room >= TITLE_MIN_WIDTH {
                    follow_button(app, ui);
                }
            });
        });
        // Beside the buttons there is no room for it in a thin panel.
        if ui.available_width() < TITLE_MIN_WIDTH {
            follow_button(app, ui);
        }
        if next_one && !next_one_beside {
            ui.add_space(6.0);
            ui.horizontal(|ui| next_one_button(app, ui));
        }
        ui.add_space(8.0);
        contents(app, ui);
    });
    select(app, ui, response.response.rect);
    let current_width = response.response.rect.width();
    if (app.settings.lyrics_width - current_width).abs() > 1.0
        && super::panel_width_chosen(ui.ctx(), "lyrics-panel", &fit)
    {
        app.settings.lyrics_width = current_width;
        app.actions.push(Action::SettingsChanged);
    }
}

/// The size the lyrics' own window first opens at.
const POPOUT_SIZE: egui::Vec2 = vec2(380.0, 620.0);
/// The smallest it can be made.
const POPOUT_MIN_SIZE: egui::Vec2 = vec2(220.0, 180.0);

/// The lyrics' own window.
fn popout_viewport() -> egui::ViewportId {
    egui::ViewportId::from_hash_of("lyrics-popout")
}

/// Whether the lyrics, and so their editor, are drawn in `ctx`'s window:
/// the main window's side panel, or their own window. The editor reads its
/// keys there (round 185).
pub(super) fn drawn_in(app: &App, ctx: &egui::Context) -> bool {
    let viewport = ctx.viewport_id();
    if viewport == egui::ViewportId::ROOT {
        app.show_lyrics_panel
    } else {
        app.lyrics_popout && viewport == popout_viewport()
    }
}

/// The lyrics in a window of their own. Closing it closes them; its button
/// puts them back in the side panel. It opens where it was last left.
pub fn popout(app: &mut App, ctx: &egui::Context) {
    let builder = app.lyrics_popout_geometry.apply(
        egui::ViewportBuilder::default()
            .with_title(format!("{} - Sirensong", gettext(app.locale, "Lyrics")))
            .with_inner_size(POPOUT_SIZE)
            .with_min_inner_size(POPOUT_MIN_SIZE),
    );
    ctx.show_viewport_immediate(
        popout_viewport(),
        builder,
        |ui, _class| {
            let window = ui.ctx().clone();
            if window.input(|input| input.viewport().close_requested()) {
                app.lyrics_popout = false;
                return;
            }
            app.lyrics_popout_geometry.remember(&window);
            popout_window(app, ui);
            // The zoom keys size the lyrics here, before the keys that
            // play and pause from any of the app's windows.
            zoom_keys(app, &window);
            super::keys::handle(app, &window);
        },
    );
}

/// What fills the lyrics' own window: Follow and the way back, then the
/// lyrics as the panel shows them.
fn popout_window(app: &mut App, ui: &mut egui::Ui) {
    let palette = app.palette;
    egui::CentralPanel::default()
        .frame(
            Frame::new()
                .fill(palette.panel)
                .inner_margin(Margin::symmetric(12, 12)),
        )
        .show(ui, |ui| {
            if app.lyrics_editing() {
                dropped_lrc(app, ui.ctx());
                edit_header(app, ui, false);
                ui.add_space(8.0);
                contents(app, ui);
                return;
            }
            ui.horizontal(|ui| {
                edited_mark(app, ui);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if theme::icon_button(
                        ui,
                        Icon::PanelRight,
                        18.0,
                        palette.secondary,
                        palette.text,
                        &gettext(app.locale, "Put the lyrics back in the side panel"),
                    )
                    .clicked()
                    {
                        app.actions.push(Action::PopOutLyrics(false));
                    }
                    pencil_button(app, ui);
                    if super::lyrics_edit::next_one_shown(app) {
                        next_one_button(app, ui);
                    }
                    follow_button(app, ui);
                });
            });
            ui.add_space(8.0);
            contents(app, ui);
        });
}

/// The room Next one takes in a top bar, about (round 186).
const NEXT_ONE_WIDTH: f32 = 96.0;

/// Next one, in the top bar while the playlist's lyrics filter is on.
fn next_one_button(app: &mut App, ui: &mut egui::Ui) {
    if super::lyrics_edit::next_one_pill(app, ui).clicked() {
        app.press_next_one();
    }
}

/// An `.lrc` file dropped on the window while the lyrics are edited in it
/// is imported, as Import .lrc… would (round 186).
fn dropped_lrc(app: &mut App, ctx: &egui::Context) {
    let dropped = ctx.input(|input| {
        input
            .raw
            .dropped_files
            .iter()
            .map(|file| file.path().to_path_buf())
            .find(|path| {
                path.extension()
                    .is_some_and(|extension| extension.eq_ignore_ascii_case("lrc"))
            })
    });
    if let Some(path) = dropped {
        app.import_dropped_lyrics(path);
    }
}

/// The pane's top bar while the lyrics are edited: the title where there
/// is room for it, then Next one (with the lyrics filter on), Tap timing,
/// Undo, Show original, Reset, Done and More, on a second row in a narrow
/// pane.
fn edit_header(app: &mut App, ui: &mut egui::Ui, title: bool) {
    let palette = app.palette;
    // The buttons' room, about: the six, and Next one when it shows.
    let next_one = if super::lyrics_edit::next_one_shown(app) {
        NEXT_ONE_WIDTH
    } else {
        0.0
    };
    let bar_width = 466.0 + next_one;
    let room = ui.available_width();
    let titled = title && room >= bar_width + 90.0;
    if titled || room >= bar_width {
        ui.horizontal(|ui| {
            if titled {
                ui.add_space(4.0);
                theme::text(
                    ui,
                    gettext(app.locale, "Lyrics"),
                    theme::bold(18.0),
                    palette.text,
                );
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                super::lyrics_edit::bar(app, ui);
            });
        });
    } else {
        // As tall as its rows: a wrapping layout of the pane's own would
        // take all its height and centre the buttons in it.
        ui.allocate_ui_with_layout(
            vec2(room, 0.0),
            Layout::right_to_left(Align::Min).with_main_wrap(true),
            |ui| {
                ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
                super::lyrics_edit::bar(app, ui);
            },
        );
    }
}

/// The pencil that opens the editor, on a computer, for a song's lyrics
/// once they are in (or known to be missing).
fn pencil_button(app: &mut App, ui: &mut egui::Ui) {
    if !app.lyrics_editable()
        || super::phone::panes::enabled()
        || !matches!(app.lyrics, Loadable::Loaded(_))
        || app.game_hiding().is_some()
    {
        return;
    }
    if theme::icon_button(
        ui,
        Icon::Pencil,
        17.0,
        app.palette.secondary,
        app.palette.text,
        &gettext(app.locale, "Edit lyrics"),
    )
    .clicked()
    {
        app.open_lyrics_editor(None);
    }
}

/// "Edited", small, beside the title when the lyrics shown are an edit.
fn edited_mark(app: &App, ui: &mut egui::Ui) {
    if app.lyrics_shown_edited() {
        theme::text(
            ui,
            pgettext(app.locale, "lyrics", "Edited"),
            theme::regular(11.5),
            app.palette.secondary.gamma_multiply(0.8),
        );
    }
}

/// "Add lyrics" under the word that there are none.
fn add_lyrics_button(app: &mut App, ui: &mut egui::Ui) {
    if !app.lyrics_editable() || super::phone::panes::enabled() {
        return;
    }
    ui.add_space(14.0);
    ui.vertical_centered(|ui| {
        if theme::pill_button(ui, &app.palette, &gettext(app.locale, "Add lyrics"), false)
            .clicked()
        {
            app.open_lyrics_editor(None);
        }
    });
}

/// Picks the song back up after scrolling by hand, while there is one to.
fn follow_button(app: &mut App, ui: &mut egui::Ui) {
    let loaded = matches!(&app.lyrics, Loadable::Loaded(Some(_)));
    if loaded
        && !app.lyrics_following
        && theme::pill_button(
            ui,
            &app.palette,
            &pgettext(app.locale, "lyrics", "Follow"),
            false,
        )
        .clicked()
    {
        app.lyrics_following = true;
        app.lyrics_line_shown = None;
    }
}

/// While a song is being guessed its words would give it away.
fn hidden_for_game(app: &App, ui: &mut egui::Ui) -> bool {
    if app.game_hiding().is_none() {
        return false;
    }
    widgets::empty_state(
        ui,
        &app.palette,
        Icon::Gamepad,
        &gettext(app.locale, "Lyrics are hidden while you guess"),
        &gettext(app.locale, "They come back when the song is revealed."),
    );
    true
}

/// Ctrl and the wheel, or a pinch, over the lyrics make their words larger
/// or smaller, kept with the settings.
fn zoom_lyrics(app: &mut App, ui: &egui::Ui) {
    if !ui.rect_contains_pointer(ui.max_rect()) {
        return;
    }
    let factor = ui.input(|input| lyrics_zoom_factor(&input.events));
    if (factor - 1.0).abs() > f32::EPSILON {
        app.actions
            .push(Action::SetLyricsScale(app.settings.lyrics_scale * factor));
    }
}

/// How much one notch of the wheel, with Ctrl, sizes the lyrics: a tenth.
const WHEEL_ZOOM_STEP: f32 = 0.1;

/// This frame's zoom over the lyrics, read from the wheel's own events:
/// egui's zoom turns one notch into several times the size. A notch is a
/// tenth larger or smaller; a touchpad's fine scrolling counts the same
/// per notch's worth of points; a pinch keeps its own factor. One frame
/// never sizes by more than a quarter.
fn lyrics_zoom_factor(events: &[egui::Event]) -> f32 {
    let mut factor = 1.0_f32;
    for event in events {
        match event {
            egui::Event::MouseWheel {
                unit,
                delta,
                modifiers,
                ..
            } if modifiers.ctrl || modifiers.command => {
                let notches = match unit {
                    egui::MouseWheelUnit::Point => delta.y / 50.0,
                    egui::MouseWheelUnit::Line | egui::MouseWheelUnit::Page => delta.y.signum(),
                };
                factor *= (1.0 + WHEEL_ZOOM_STEP).powf(notches);
            }
            egui::Event::Zoom(pinch) => factor *= pinch,
            _ => {}
        }
    }
    factor.clamp(0.8, 1.25)
}

/// A press in the panel, or the keyboard's focus in it, selects the lyrics: an
/// outline says so, and the interface's zoom keys size only their words until
/// a press or the focus goes elsewhere.
fn select(app: &mut App, ui: &egui::Ui, panel: Rect) {
    if ui.input(|input| input.pointer.any_pressed()) {
        let inside = ui.input(|input| {
            input
                .pointer
                .interact_pos()
                .is_some_and(|at| panel.contains(at))
        });
        // Not through a menu or a dialog over the panel.
        app.lyrics_selected = inside && ui.rect_contains_pointer(panel);
    }
    if let Some(focused) = ui.memory(|memory| memory.focused())
        && let Some(response) = ui.ctx().read_response(focused)
    {
        app.lyrics_selected = panel.contains(response.rect.center());
    }
    if !app.lyrics_selected {
        return;
    }
    zoom_keys(app, ui.ctx());
    ui.painter().rect_stroke(
        panel.shrink(1.0),
        egui::CornerRadius::same(4),
        egui::Stroke::new(1.5, app.palette.accent),
        egui::StrokeKind::Inside,
    );
}

/// How much a press of a zoom key changes the lyrics' size.
const ZOOM_KEY_STEP: f32 = 0.1;

/// The interface's zoom keys, taken before egui sees them, size the lyrics.
fn zoom_keys(app: &mut App, ctx: &egui::Context) {
    use egui::gui_zoom::kb_shortcuts;
    let (larger, smaller, usual) = ctx.input_mut(|input| {
        (
            input.consume_shortcut(&kb_shortcuts::ZOOM_IN)
                || input.consume_shortcut(&kb_shortcuts::ZOOM_IN_SECONDARY),
            input.consume_shortcut(&kb_shortcuts::ZOOM_OUT),
            input.consume_shortcut(&kb_shortcuts::ZOOM_RESET),
        )
    });
    let scale = app.settings.lyrics_scale;
    let scale = if usual {
        1.0
    } else if larger {
        scale + ZOOM_KEY_STEP
    } else if smaller {
        scale - ZOOM_KEY_STEP
    } else {
        return;
    };
    app.actions.push(Action::SetLyricsScale(scale));
}

fn contents(app: &mut App, ui: &mut egui::Ui) {
    zoom_lyrics(app, ui);
    let line_size = LINE_SIZE * crate::settings::lyrics_scale(app.settings.lyrics_scale);
    if hidden_for_game(app, ui) {
        return;
    }
    if app.lyrics_editing() {
        super::lyrics_edit::editor(app, ui);
        return;
    }
    let palette = app.palette;
    let Some(now) = app.now_playing_shown() else {
        widgets::empty_state(
            ui,
            &palette,
            Icon::Mic,
            &gettext(app.locale, "Nothing playing"),
            &gettext(app.locale, "Play a song to see its lyrics."),
        );
        return;
    };
    let lyrics = match &app.lyrics {
        Loadable::NotLoaded | Loadable::Loading => {
            if !app.network_reachable {
                widgets::empty_state(
                    ui,
                    &palette,
                    Icon::WifiOff,
                    &gettext(app.locale, "You're offline"),
                    &gettext(
                        app.locale,
                        "Sirensong will reconnect automatically when your connection returns.",
                    ),
                );
            } else {
                widgets::loading_row(ui, &palette, app.locale);
            }
            return;
        }
        Loadable::Failed(error) => {
            if !app.network_reachable {
                widgets::empty_state(
                    ui,
                    &palette,
                    Icon::WifiOff,
                    &gettext(app.locale, "You're offline"),
                    &gettext(
                        app.locale,
                        "Sirensong will reconnect automatically when your connection returns.",
                    ),
                );
                return;
            }
            let message = gettext(
                app.locale,
                // Translators: Keep {error} unchanged. It is the original failure detail.
                "Couldn't fetch the lyrics: {error}",
            )
            .replace("{error}", error);
            ui.add_space(8.0);
            theme::text(ui, message, theme::regular(13.0), palette.secondary);
            ui.add_space(8.0);
            if theme::pill_button(ui, &palette, &gettext(app.locale, "Try again"), false).clicked()
            {
                app.request_lyrics();
            }
            return;
        }
        Loadable::Loaded(None) => {
            widgets::empty_state(
                ui,
                &palette,
                Icon::Mic,
                &gettext(app.locale, "No lyrics"),
                &gettext(app.locale, "No lyrics found for this track."),
            );
            add_lyrics_button(app, ui);
            return;
        }
        Loadable::Loaded(Some(lyrics)) if lyrics.instrumental => {
            widgets::empty_state(
                ui,
                &palette,
                Icon::Music,
                &gettext(app.locale, "Instrumental"),
                &gettext(app.locale, "No timed lyrics for this track."),
            );
            add_lyrics_button(app, ui);
            return;
        }
        Loadable::Loaded(Some(lyrics)) => lyrics.clone(),
    };

    let active = lyrics.active_line(now.position_ms);
    let follow = app.lyrics_following && app.lyrics_line_shown != Some(active);
    let editable = app.lyrics_editable();
    let mut open_editor_at = None;
    // The line being sung is bold and in the accent colour; every other
    // line is quiet, regular text, the same before and after it has been
    // sung. A line takes 220 ms to light up or fade, as in omarchy-lyrics.
    let quiet = palette.text.gamma_multiply(0.45);
    let scroll = crate::autoscroll::show(
        ui,
        egui::ScrollArea::vertical()
            .id_salt("lyrics-scroll")
            .auto_shrink([false, false]),
        egui::Vec2b::new(false, true),
        |ui| {
            // Before the first line there is nothing to highlight, so the
            // panel sits at the top rather than wherever it was left.
            if follow && lyrics.synced && active.is_none() {
                let top = ui.cursor().min;
                ui.scroll_to_rect(
                    egui::Rect::from_min_size(top, egui::vec2(1.0, 1.0)),
                    Some(Align::Min),
                );
            }
            ui.add_space(12.0);
            for (index, line) in lyrics.lines.iter().enumerate() {
                let is_active = active == Some(index);
                let lit = ui.ctx().animate_bool_with_time(
                    egui::Id::new("lyric-line").with(index),
                    is_active,
                    crate::motion::seconds(ui.ctx(), LIGHT_UP_SECONDS),
                );
                let font = if lit > 0.5 {
                    theme::bold(line_size)
                } else {
                    theme::regular(line_size)
                };
                // A timed line with no words is the band playing on.
                // Vacuum: names in the words are swapped for their stand-ins.
                let shown = crate::vacuum::gate::text(&line.text);
                let text = if line.text.is_empty() && lyrics.synced {
                    "\u{266a}"
                } else {
                    shown.as_ref()
                };
                // A line filling word by word waits in the plain text colour
                // and takes the accent as it's sung.
                let sung = (lit > 0.0)
                    .then(|| sung_part(app, &lyrics, index, text, now.position_ms))
                    .flatten();
                let color = if sung.is_some() {
                    blend(quiet, palette.text, lit)
                } else {
                    blend(quiet, palette.accent, lit)
                };
                let sense = if lyrics.synced || editable {
                    Sense::click()
                } else {
                    Sense::hover()
                };
                let width = ui.available_width();
                let font_used = font.clone();
                // A line laid out here (word by word, or right to left) is
                // hit-tested on the galley drawn.
                let mut drawn = None;
                let response = if let Some(sung) = sung {
                    let galley = crate::bidi::layout(
                        ui.painter(),
                        text,
                        font,
                        color,
                        ui.available_width(),
                        usize::MAX,
                        None,
                    );
                    let response = ui.add(egui::Label::new(galley.clone()).sense(sense));
                    drawn = Some(galley.clone());
                    paint_sung(
                        ui.painter(),
                        response.rect.min,
                        &galley,
                        sung,
                        palette.accent.gamma_multiply(lit),
                    );
                    if is_active && now.playing && sung < text.chars().count() as f32 {
                        ui.ctx()
                            .request_repaint_after(std::time::Duration::from_millis(33));
                    }
                    response
                } else if crate::bidi::is_rtl(text) {
                    let galley = crate::bidi::layout(
                        ui.painter(),
                        text,
                        font,
                        color,
                        ui.available_width(),
                        usize::MAX,
                        None,
                    );
                    drawn = Some(galley.clone());
                    ui.add(egui::Label::new(galley).sense(sense))
                } else {
                    ui.add(
                        egui::Label::new(egui::RichText::new(text).font(font).color(color))
                            .sense(sense),
                    )
                };
                crate::autoscroll::row(ui, &response);
                let rect = response.rect;
                if editable && response.double_clicked() {
                    // The second click of a double click: the editor opens
                    // with the caret at the letter, and the first click's
                    // seek never happens.
                    let char = response
                        .interact_pointer_pos()
                        .map_or(0, |at| match &drawn {
                            Some(galley) => {
                                let index =
                                    galley.cursor_from_pos(at - label_pos(rect, galley)).index;
                                same_letter(&line.text, galley.text(), usize::from(index))
                            }
                            None => {
                                let galley =
                                    ui.painter()
                                        .layout(text.to_owned(), font_used, color, width);
                                usize::from(galley.cursor_from_pos(at - rect.min).index)
                            }
                        })
                        .min(line.text.chars().count());
                    open_editor_at = Some(crate::lyrics_edit::Caret {
                        line: index,
                        field: crate::lyrics_edit::Field::Text,
                        char,
                    });
                } else if lyrics.synced
                    && response.clicked()
                    && let Some(at_ms) = line.at_ms
                {
                    if editable && response.clicked_by(egui::PointerButton::Primary) {
                        // A click of the mouse may be a double click's
                        // first: it seeks once one can no longer follow.
                        let wait = ui
                            .ctx()
                            .options(|options| options.input_options.max_double_click_delay);
                        app.lyrics_seek_due = Some((at_ms, ui.input(|input| input.time) + wait));
                    } else {
                        // From the keyboard or a screen reader there is
                        // no double click to wait for.
                        app.actions.push(Action::Seek(at_ms));
                        app.lyrics_following = true;
                    }
                }
                if is_active && follow {
                    show_sung_line(ui, rect, None);
                }
                ui.add_space(LINE_GAP);
            }
            // Words without timing can only be followed by the clock: sit
            // at the part of the text the song is probably at.
            if app.lyrics_following && !lyrics.synced && now.duration_ms > 0 {
                let fraction =
                    (f64::from(now.position_ms) / f64::from(now.duration_ms)).clamp(0.0, 1.0);
                let content = ui.min_rect();
                let y = content.top() + content.height() * fraction as f32;
                ui.scroll_to_rect(
                    egui::Rect::from_min_max(
                        egui::pos2(content.left(), y),
                        egui::pos2(content.right(), y + 1.0),
                    ),
                    Some(Align::Center),
                );
            }
            // Room for the last line to rise to where a sung line sits.
            ui.add_space((ui.clip_rect().height() * (1.0 - SUNG_LINE_AT)).max(60.0));
        },
    );
    crate::autoscroll::lyrics(ui, scroll.id);
    if let Some(place) = open_editor_at {
        app.open_lyrics_editor(Some(place));
        ui.ctx().request_repaint();
    }
    seek_when_due(app, ui);
    // Scrolling by hand means the reader wants to look elsewhere; the
    // Follow button in the header picks the song back up.
    if ui.rect_contains_pointer(scroll.inner_rect)
        && ui.input(|input| input.smooth_scroll_delta.y != 0.0)
    {
        app.lyrics_following = false;
    }
    app.lyrics_line_shown = Some(active);
}

/// Where `egui::Label` paints a galley it was given, in `rect`.
fn label_pos(rect: Rect, galley: &egui::Galley) -> egui::Pos2 {
    match galley.job.halign {
        Align::LEFT => rect.left_top(),
        Align::Center => rect.center_top(),
        Align::RIGHT => rect.right_top(),
    }
}

/// The letter of `text` at letter `at` of `drawn`, the same words laid out
/// with their spaces made one (a row break is one too): a letter is found
/// by how many letters come before it.
fn same_letter(text: &str, drawn: &str, at: usize) -> usize {
    let mut letters = drawn
        .chars()
        .take(at)
        .filter(|c| !c.is_whitespace())
        .count();
    let before_a_letter = drawn.chars().nth(at).is_some_and(|c| !c.is_whitespace());
    if letters == 0 && !before_a_letter {
        return 0;
    }
    for (index, c) in text.chars().enumerate() {
        if c.is_whitespace() {
            continue;
        }
        if letters == 0 {
            // Just before this letter.
            return index;
        }
        letters -= 1;
        if letters == 0 && !before_a_letter {
            // Just after the last letter before the space clicked.
            return index + 1;
        }
    }
    text.chars().count()
}

/// How long past its time a click's seek is still made: a frame that came
/// much later (the pane hidden and shown again, the window asleep) finds a
/// click no one is waiting on any more.
const SEEK_LATE: f64 = 1.0;

/// A click on a line seeks once a double click can no longer follow it.
fn seek_when_due(app: &mut App, ui: &egui::Ui) {
    let Some((at_ms, due)) = app.lyrics_seek_due else {
        return;
    };
    let now = ui.input(|input| input.time);
    if now > due + SEEK_LATE {
        app.lyrics_seek_due = None;
    } else if now > due {
        app.lyrics_seek_due = None;
        app.actions.push(Action::Seek(at_ms));
        app.lyrics_following = true;
    } else {
        ui.ctx()
            .request_repaint_after(std::time::Duration::from_secs_f64(due - now + 0.01));
    }
}

pub fn fullscreen(app: &mut App, ui: &mut egui::Ui) {
    egui::CentralPanel::default()
        .frame(Frame::new().fill(theme::Palette::dark().window))
        .show(ui, |ui| {
            let rect = ui.max_rect();
            background(app, ui, rect);
            // The empty space is the backdrop's switch, as the player bar's
            // is its visualizer's. Everything drawn after this takes its own
            // clicks, and a drag is no click.
            #[cfg(feature = "milkdrop")]
            if ui
                .interact(rect, ui.id().with("lyrics-backdrop"), Sense::click())
                .clicked()
            {
                app.actions.push(Action::ToggleLyricsMilkdrop);
            }
            let top = theme::titlebar_inset(ui.ctx()) + 24.0;
            if app.now_playing_shown().is_some() && rect.width() >= COVER_BESIDE_MIN_WIDTH {
                with_cover(app, ui, rect, top);
                return;
            }
            let width = fullscreen_content_width(rect.width());
            let region = Rect::from_min_max(
                pos2(rect.center().x - width / 2.0, rect.top() + top),
                pos2(rect.center().x + width / 2.0, rect.bottom()),
            );
            let mut content = ui.new_child(UiBuilder::new().max_rect(region));
            fullscreen_header(app, &mut content);
            content.add_space(20.0);
            track_heading(app, &mut content);
            content.add_space(16.0);
            fullscreen_contents(app, &mut content);
        });
}

/// The widest the lyrics get beside the cover, so lines stay easy to read.
const LYRICS_BESIDE_WIDTH: f32 = 640.0;

/// The narrowest window that shows the cover beside the lyrics; narrower
/// ones keep a single column with a small cover in the heading.
const COVER_BESIDE_MIN_WIDTH: f32 = 900.0;

/// Full screen with the cover large: beside the lyrics when there are
/// words to follow, and alone in the middle when there are none, a calm
/// view of what is playing.
fn with_cover(app: &mut App, ui: &mut egui::Ui, rect: Rect, top: f32) {
    let outer = Rect::from_min_max(
        pos2(rect.left() + 48.0, rect.top() + top),
        pos2(rect.right() - 48.0, rect.bottom() - 40.0),
    );
    let mut header = ui.new_child(UiBuilder::new().max_rect(outer));
    fullscreen_header(app, &mut header);
    let below = Rect::from_min_max(
        pos2(outer.left(), header.min_rect().bottom() + 24.0),
        outer.max,
    );
    // The cover moves aside only for words to read. While they load it
    // stays in the middle, so a song that turns out to have none never
    // moves at all.
    let words = matches!(&app.lyrics, Loadable::Loaded(Some(lyrics)) if !lyrics.instrumental);
    // The queue docks right while its flag is on, in both arrangements.
    // Without it the room below is untouched, preserving the stock layout.
    let gap = 64.0;
    let queue_width = if app.show_queue_panel {
        // Shared with the side panel's persisted width; the column's drag
        // strip below writes the same field.
        app.settings.queue_width.clamp(
            super::queue::FULLSCREEN_COLUMN_MIN,
            super::queue::FULLSCREEN_COLUMN_MAX,
        )
    } else {
        0.0
    };
    let queue_gap = if app.show_queue_panel { gap } else { 0.0 };
    let lyrics_end = below.right() - queue_width - queue_gap;
    if app.show_queue_panel {
        let queue_rect = Rect::from_min_max(
            pos2(below.right() - queue_width, below.top()),
            pos2(below.right(), below.bottom()),
        );
        let mut queue_ui = ui.new_child(UiBuilder::new().max_rect(queue_rect));
        super::queue::fullscreen_column(app, &mut queue_ui);
    }
    if words {
        if app.show_queue_panel {
            // The cover docks left; the lyrics take the middle that remains.
            let room = lyrics_end - below.left();
            let side = (room * 0.42).min(below.height() - 90.0).clamp(160.0, 520.0);
            let column = Rect::from_min_size(
                pos2(below.left(), below.center().y - (side + 90.0) / 2.0),
                vec2(side, side + 90.0),
            );
            big_cover(app, ui, column, Align::Min);
            let lyrics_avail = lyrics_end - column.right() - gap;
            let lyrics_width = lyrics_avail.clamp(80.0, LYRICS_BESIDE_WIDTH);
            // Centre the block between the cover and the queue when there is
            // room to spare; it hugs the cover on narrow windows.
            let lyrics_x = column.right() + gap + (lyrics_avail - lyrics_width).max(0.0) / 2.0;
            let lyrics = Rect::from_min_max(
                pos2(lyrics_x, below.top()),
                pos2(lyrics_x + lyrics_width, below.bottom()),
            );
            let mut content = ui.new_child(UiBuilder::new().max_rect(lyrics));
            fullscreen_contents(app, &mut content);
        } else {
            // The cover and the lyrics are one group, centred in the window.
            let side = (below.width() * 0.38)
                .min(below.height() - 90.0)
                .clamp(200.0, 520.0);
            let lyrics_width = (below.width() - side - gap).min(LYRICS_BESIDE_WIDTH);
            let left = below.center().x - (side + gap + lyrics_width) / 2.0;
            let column = Rect::from_min_size(
                pos2(left, below.center().y - (side + 90.0) / 2.0),
                vec2(side, side + 90.0),
            );
            big_cover(app, ui, column, Align::Min);
            let lyrics = Rect::from_min_max(
                pos2(column.right() + gap, below.top()),
                pos2(column.right() + gap + lyrics_width, below.bottom()),
            );
            let mut content = ui.new_child(UiBuilder::new().max_rect(lyrics));
            fullscreen_contents(app, &mut content);
        }
    } else {
        let span = Rect::from_min_max(
            pos2(below.left(), below.top()),
            pos2(lyrics_end, below.bottom()),
        );
        // Without the queue the span is the whole room, matching the stock
        // centred cover exactly.
        let min_side = if app.show_queue_panel { 160.0 } else { 200.0 };
        let side = (span.height() - 140.0)
            .min(span.width() * 0.5)
            .clamp(min_side, 560.0);
        let column = Rect::from_center_size(span.center(), vec2(side, side + 90.0));
        big_cover(app, ui, column, Align::Center);
        // Why there are no words, quietly, under the song, or that they
        // are still being fetched.
        let (heading, detail) = match &app.lyrics {
            Loadable::Loaded(Some(_)) => (
                gettext(app.locale, "Instrumental"),
                gettext(app.locale, "No timed lyrics for this track."),
            ),
            Loadable::Loaded(None) => (
                gettext(app.locale, "No lyrics"),
                gettext(app.locale, "No lyrics found for this track."),
            ),
            Loadable::Failed(error) => (
                gettext(
                    app.locale,
                    // Translators: Keep {error} unchanged. It is the original failure detail.
                    "Couldn't fetch the lyrics: {error}",
                )
                .replace("{error}", error)
                .into(),
                Default::default(),
            ),
            Loadable::NotLoaded | Loadable::Loading => {
                (gettext(app.locale, "Loading…"), Default::default())
            }
        };
        let heading = ui.painter().text(
            pos2(column.center().x, column.bottom() + 8.0),
            egui::Align2::CENTER_TOP,
            heading,
            theme::semibold(13.0),
            Color32::from_gray(200),
        );
        if matches!(app.lyrics, Loadable::Failed(_)) {
            let retry = Rect::from_center_size(
                pos2(column.center().x, heading.bottom() + 24.0),
                vec2(column.width(), 32.0),
            );
            let mut retry_ui = ui.new_child(
                UiBuilder::new()
                    .max_rect(retry)
                    .layout(Layout::top_down(Align::Center)),
            );
            let label = gettext(app.locale, "Try again");
            if theme::pill_button(&mut retry_ui, &theme::Palette::dark(), &label, false).clicked() {
                app.actions.push(Action::RetryLyrics);
            }
            return;
        }
        ui.painter().text(
            pos2(column.center().x, heading.bottom() + 4.0),
            egui::Align2::CENTER_TOP,
            detail,
            theme::regular(13.0),
            Color32::from_gray(170),
        );
    }
}

/// The playing song's cover filling the top of `column`, with its title and
/// artists beneath, aligned to its left edge or centred.
fn big_cover(app: &mut App, ui: &mut egui::Ui, column: Rect, align: Align) {
    let Some(now) = app.now_playing_shown() else {
        return;
    };
    let side = column.width();
    let cover = Rect::from_min_size(column.min, vec2(side, side));
    let radius = 10.0;
    ui.painter().add(
        egui::epaint::Shadow {
            offset: [0, 18],
            blur: 48,
            spread: 0,
            color: Color32::from_black_alpha(140),
        }
        .as_shape(cover, radius),
    );
    widgets::playing_cover(
        ui,
        &theme::Palette::dark(),
        app.backend.art(),
        "fullscreen-lyrics",
        now.art_url.as_deref().or(now.art_small.as_deref()),
        cover,
        radius,
    );
    let art = now.art_url.is_some() || now.art_small.is_some();
    cover_opens_immersive(app, ui, cover, art);
    let words = Rect::from_min_max(pos2(column.left(), cover.bottom() + 18.0), column.max);
    let mut text = ui.new_child(
        UiBuilder::new()
            .max_rect(words)
            .layout(Layout::top_down(align)),
    );
    text.spacing_mut().item_spacing.y = 4.0;
    text.add(
        egui::Label::new(
            egui::RichText::new(&now.title)
                .font(theme::semibold(22.0))
                .color(Color32::WHITE),
        )
        .truncate(),
    );
    text.add(
        egui::Label::new(
            egui::RichText::new(&now.subtitle)
                .font(theme::regular(14.0))
                .color(Color32::from_gray(225)),
        )
        .truncate(),
    );
}

fn fullscreen_content_width(viewport_width: f32) -> f32 {
    let available = (viewport_width - 48.0).max(0.0);
    (viewport_width * 0.72).clamp(400.0, 960.0).min(available)
}

fn preferred_backdrop_art(small: Option<String>, large: Option<String>) -> Option<String> {
    small.or(large)
}

/// How bright the brightest of the picture may stay behind the words, so a
/// white preset reads like the dimmed art does.
#[cfg(any(test, feature = "milkdrop"))]
const BACKDROP_GLOW: f32 = 0.2;
/// The dimming's limits: even a dark preset's sparks stay this far under the
/// white of the words, and a bright one is never lost altogether.
#[cfg(any(test, feature = "milkdrop"))]
const BACKDROP_DIM: std::ops::RangeInclusive<f32> = 0.2..=0.32;

/// How much of the picture's brightness to keep, for one this bright.
#[cfg(any(test, feature = "milkdrop"))]
fn backdrop_dim(glow: f32) -> f32 {
    (BACKDROP_GLOW / glow.max(0.01)).clamp(*BACKDROP_DIM.start(), *BACKDROP_DIM.end())
}

/// MilkDrop filling `rect`, dimmed so the words stay clear whatever it draws.
/// `false` leaves the art: there is no picture yet, or none to be had.
#[cfg(feature = "milkdrop")]
fn milkdrop_backdrop(app: &mut App, ui: &mut egui::Ui, rect: Rect) -> bool {
    use crate::milkdrop::pane::{Picture, UV};
    if !app.milkdrop_behind_lyrics() {
        return false;
    }
    let ctx = ui.ctx().clone();
    let pixels = rect.size() * ctx.pixels_per_point();
    let picture = app.milkdrop_picture(&ctx, [pixels.x, pixels.y]);
    let Picture::Frame(texture) = picture else {
        if picture == Picture::Waiting {
            ctx.request_repaint_after(std::time::Duration::from_millis(100));
        } else {
            // No MilkDrop to be had: as if the art was never clicked.
            app.actions.push(Action::LeaveImmersive);
        }
        return false;
    };
    app.immersive_arrived();
    let dim = ctx.animate_value_with_time(
        egui::Id::new("lyrics-backdrop-dim"),
        backdrop_dim(app.milkdrop_glow()),
        crate::motion::seconds(&ctx, 0.5),
    );
    let tint = Color32::from_gray((dim * 255.0).round() as u8);
    ui.painter()
        .with_clip_rect(rect)
        .image(texture, rect, UV, tint);
    if app.now_playing().is_some_and(|now| now.playing) {
        theme::visualiser_frame(&ctx, Some(app.milkdrop_pane_fps()));
    }
    true
}

/// MilkDrop alone, edge to edge and at full brightness, under the root of the
/// window so that the player bar comes and goes over it without resizing it.
/// Returns whether the controls show.
#[cfg(feature = "milkdrop")]
pub fn immersive(app: &mut App, ui: &mut egui::Ui) -> bool {
    use crate::milkdrop::pane::{Picture, UV};
    let ctx = ui.ctx().clone();
    let rect = ctx.viewport_rect();
    ui.painter().rect_filled(rect, 0.0, Color32::BLACK);
    let pixels = rect.size() * ctx.pixels_per_point();
    match app.milkdrop_picture(&ctx, [pixels.x, pixels.y]) {
        Picture::Frame(texture) => {
            ui.painter().image(texture, rect, UV, Color32::WHITE);
        }
        Picture::Waiting => ctx.request_repaint_after(std::time::Duration::from_millis(100)),
        Picture::None => app.actions.push(Action::LeaveImmersive),
    }
    if app.now_playing().is_some_and(|now| now.playing) {
        theme::visualiser_frame(&ctx, Some(app.milkdrop_pane_fps()));
    }
    let moved = ctx.input(|input| input.pointer.delta() != egui::Vec2::ZERO);
    let now = ctx.input(|input| input.time);
    let left = app.immersive_controls(moved, now);
    match left {
        Some(left) => ctx.request_repaint_after(std::time::Duration::from_secs_f64(left)),
        None => ctx.set_cursor_icon(egui::CursorIcon::None),
    }
    left.is_some()
}

/// Everything in immersive mode that is not a control: any click there brings
/// the view back.
#[cfg(feature = "milkdrop")]
pub fn immersive_click(app: &mut App, ui: &mut egui::Ui) {
    egui::CentralPanel::default()
        .frame(Frame::new())
        .show(ui, |ui| {
            let rect = ui.max_rect();
            if ui
                .interact(rect, ui.id().with("immersive"), Sense::click())
                .clicked()
            {
                app.actions.push(Action::LeaveImmersive);
            }
        });
}

/// The cover is the way into immersive mode, if there is MilkDrop to go to.
fn cover_opens_immersive(app: &mut App, ui: &egui::Ui, cover: Rect, art: bool) {
    #[cfg(feature = "milkdrop")]
    if art
        && ui
            .interact(cover, ui.id().with("lyrics-cover"), Sense::click())
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .clicked()
    {
        app.actions.push(Action::EnterImmersive);
    }
    #[cfg(not(feature = "milkdrop"))]
    let _ = (app, ui, cover, art);
}

fn background(app: &mut App, ui: &mut egui::Ui, rect: Rect) {
    theme::apply_local(ui, &theme::Palette::dark());
    #[cfg(feature = "milkdrop")]
    if milkdrop_backdrop(app, ui, rect) {
        return;
    }
    let art = app
        .now_playing_shown()
        .and_then(|now| preferred_backdrop_art(now.art_small, now.art_url));
    let painter = ui.painter().with_clip_rect(rect);
    let image = app
        .lyrics_backdrop
        .texture(ui.ctx(), app.backend.art(), art.as_deref())
        .map(|texture| (texture.id(), texture.size_vec2()));
    // Art that fills its picture is one layer the size of the window, already
    // as dark as it ends up. The art, a veil and a gradient were three, and
    // every frame draws them all again, whatever small thing moved.
    let (tint, veil) = backdrop_layers(image.map(|_| app.lyrics_backdrop.is_opaque()));
    if let (Some((texture, size)), Some(tint)) = (image, tint) {
        let uv = cover_uv(rect.size(), size);
        let tint = tint.map(Color32::from_gray);
        painter.add(shaded_image(texture, rect, uv, tint));
    }
    if let Some(veil) = veil {
        let [top, bottom] = veil.map(Color32::from_black_alpha);
        painter.add(widgets::vertical_gradient(rect, top, bottom));
    }
}

/// How much of its light the backdrop keeps at the top of the view and at
/// the bottom. It darkens downwards, so the words and the player bar read
/// over any cover.
const BACKDROP_LIGHT: [f32; 2] = [135.0 / 255.0, 135.0 / 255.0 * 160.0 / 255.0];

/// The tint of the blurred art before anything darkens it.
const BACKDROP_ART: u8 = 180;

/// What the backdrop paints, each as its shade at the top and at the bottom
/// of the view: the tint of the blurred art, and black over the whole view.
///
/// `art` is whether the art fills its whole picture, `None` while there is
/// no art. Art that does is tinted as dark as the black would make it and
/// needs no black: one layer the size of the window instead of two. A cover
/// with see-through parts shows the window through them, which only the
/// black darkens, so it keeps its own tint and the black over it. Without
/// art the black lies over the bare window.
fn backdrop_layers(art: Option<bool>) -> (Option<[u8; 2]>, Option<[u8; 2]>) {
    let black = BACKDROP_LIGHT.map(|light| (255.0 * (1.0 - light)).round() as u8);
    match art {
        Some(true) => {
            let tint = |light: f32| (f32::from(BACKDROP_ART) * light).round() as u8;
            (Some(BACKDROP_LIGHT.map(tint)), None)
        }
        Some(false) => (Some([BACKDROP_ART; 2]), Some(black)),
        None => (None, Some(black)),
    }
}

/// `texture` over `rect`, cut to `uv` and tinted from `top` down to `bottom`.
fn shaded_image(
    texture: egui::TextureId,
    rect: Rect,
    uv: Rect,
    [top, bottom]: [Color32; 2],
) -> egui::Shape {
    let mut mesh = egui::Mesh::with_texture(texture);
    for (pos, uv, color) in [
        (rect.left_top(), uv.left_top(), top),
        (rect.right_top(), uv.right_top(), top),
        (rect.right_bottom(), uv.right_bottom(), bottom),
        (rect.left_bottom(), uv.left_bottom(), bottom),
    ] {
        mesh.vertices.push(egui::epaint::Vertex { pos, uv, color });
    }
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(0, 2, 3);
    egui::Shape::mesh(mesh)
}

fn cover_uv(view: egui::Vec2, image: egui::Vec2) -> Rect {
    let ratio = (view.x / view.y.max(1.0)) / (image.x / image.y.max(1.0));
    let size = if ratio > 1.0 {
        vec2(1.0, 1.0 / ratio)
    } else {
        vec2(ratio, 1.0)
    };
    Rect::from_center_size(pos2(0.5, 0.5), size)
}

fn fullscreen_header(app: &mut App, ui: &mut egui::Ui) {
    let palette = theme::Palette::dark();
    ui.horizontal(|ui| {
        theme::text(
            ui,
            gettext(app.locale, "Lyrics"),
            theme::bold(18.0),
            palette.text,
        );
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if theme::icon_button(
                ui,
                Icon::Shrink,
                18.0,
                palette.text,
                palette.text,
                &if cfg!(target_os = "android") {
                    gettext(app.locale, "Leave full screen")
                } else {
                    gettext(app.locale, "Leave full screen (Esc)")
                },
            )
            .clicked()
            {
                app.actions.push(Action::SetLyricsFullscreen(false));
            }
            let loaded = matches!(&app.lyrics, Loadable::Loaded(Some(_)));
            if loaded
                && !app.lyrics_following
                && theme::pill_button(
                    ui,
                    &palette,
                    &pgettext(app.locale, "lyrics", "Follow"),
                    false,
                )
                .clicked()
            {
                app.actions.push(Action::FollowLyrics);
            }
        });
    });
}

fn track_heading(app: &mut App, ui: &mut egui::Ui) {
    if let Some(now) = app.now_playing_shown() {
        ui.horizontal(|ui| {
            let size = 52.0;
            let (rect, _) = ui.allocate_exact_size(vec2(size, size), Sense::hover());
            widgets::playing_cover(
                ui,
                &theme::Palette::dark(),
                app.backend.art(),
                "lyrics-heading",
                app.small_art(&now, size),
                rect,
                4.0,
            );
            let art = now.art_url.is_some() || now.art_small.is_some();
            cover_opens_immersive(app, ui, rect, art);
            ui.vertical(|ui| {
                ui.add(
                    egui::Label::new(
                        egui::RichText::new(&now.title)
                            .font(theme::semibold(22.0))
                            .color(Color32::WHITE),
                    )
                    .truncate(),
                );
                ui.add(
                    egui::Label::new(
                        egui::RichText::new(&now.subtitle)
                            .font(theme::regular(13.0))
                            .color(Color32::from_gray(235)),
                    )
                    .truncate(),
                );
            });
        });
    }
}

fn fullscreen_contents(app: &mut App, ui: &mut egui::Ui) {
    zoom_lyrics(app, ui);
    // Full screen, the lyrics are what is selected.
    zoom_keys(app, ui.ctx());
    if hidden_for_game(app, ui) {
        return;
    }
    let palette = theme::Palette::dark();
    let Some(now) = app.now_playing_shown() else {
        widgets::empty_state(
            ui,
            &palette,
            Icon::Mic,
            &gettext(app.locale, "Nothing playing"),
            &gettext(app.locale, "Play a song to see its lyrics."),
        );
        return;
    };
    let lyrics = match &app.lyrics {
        Loadable::NotLoaded | Loadable::Loading => {
            widgets::loading_row(ui, &palette, app.locale);
            return;
        }
        Loadable::Failed(error) => {
            let message = gettext(
                app.locale,
                // Translators: Keep {error} unchanged. It is the original failure detail.
                "Couldn't fetch the lyrics: {error}",
            )
            .replace("{error}", error);
            ui.add_space(8.0);
            theme::text(ui, message, theme::regular(13.0), palette.text);
            ui.add_space(8.0);
            if theme::pill_button(ui, &palette, &gettext(app.locale, "Try again"), false).clicked()
            {
                app.actions.push(Action::RetryLyrics);
            }
            return;
        }
        Loadable::Loaded(None) => {
            widgets::empty_state(
                ui,
                &palette,
                Icon::Mic,
                &gettext(app.locale, "No lyrics"),
                &gettext(app.locale, "No lyrics found for this track."),
            );
            return;
        }
        Loadable::Loaded(Some(lyrics)) if lyrics.instrumental => {
            widgets::empty_state(
                ui,
                &palette,
                Icon::Music,
                &gettext(app.locale, "Instrumental"),
                &gettext(app.locale, "No timed lyrics for this track."),
            );
            return;
        }
        Loadable::Loaded(Some(lyrics)) => lyrics.clone(),
    };

    let active = lyrics.active_line(now.position_ms);
    // A Follow click resets the remembered line after drawing. Other frames
    // record the shown line before any line-click action restores following.
    if !app
        .actions
        .iter()
        .any(|action| matches!(action, Action::FollowLyrics))
    {
        app.actions.push(Action::LyricsLineShown(active));
    }
    let viewport = ui.available_rect_before_wrap();
    let manual_scroll = ui.rect_contains_pointer(viewport)
        && ui.input(|input| {
            input.smooth_scroll_delta.y != 0.0
                || (input.pointer.primary_down() && input.pointer.delta().y != 0.0)
        });
    let following = app.lyrics_following && !manual_scroll;
    let follow = following && app.lyrics_line_shown != Some(active);
    let animation = crate::motion::scroll(ui.ctx(), 0.45);
    let size = (ui.available_width() * 0.046).clamp(28.0, 42.0)
        * crate::settings::lyrics_scale(app.settings.lyrics_scale);
    // The line being sung takes the theme's accent, though the view is
    // always dark, and grows; each line wraps
    // for its full size all along, so growing can't rewrap its words.
    // A line takes 300 ms to light up or fade.
    // A moving picture asks more of the quiet lines than a still one.
    let quiet = palette
        .text
        .gamma_multiply(if app.milkdrop_behind_lyrics() {
            0.62
        } else {
            0.42
        });
    ui.spacing_mut().scroll.fade.strength = 0.0;
    egui::ScrollArea::vertical()
        .id_salt(("fullscreen-lyrics-scroll", &now.uri))
        .auto_shrink([false, false])
        .show(ui, |ui| {
            // Before the first line there is nothing to highlight, so the
            // panel sits at the top rather than wherever it was left.
            if follow && lyrics.synced && active.is_none() {
                let top = ui.cursor().min;
                ui.scroll_to_rect_animation(
                    egui::Rect::from_min_size(top, egui::vec2(1.0, 1.0)),
                    Some(Align::Min),
                    animation,
                );
            }
            // Room for the first line to sit where a sung line sits, and for
            // the last to rise to it.
            let (padding, below) = if lyrics.synced {
                (
                    (viewport.height() * SUNG_LINE_AT - size).max(12.0),
                    viewport.height() * (1.0 - SUNG_LINE_AT),
                )
            } else {
                (12.0, 60.0)
            };
            ui.add_space(padding);
            for (index, line) in lyrics.lines.iter().enumerate() {
                let is_active = active == Some(index);
                let lit = ui.ctx().animate_bool_with_time(
                    egui::Id::new("lyric-line").with(("fullscreen", &now.uri, index)),
                    is_active,
                    crate::motion::seconds(ui.ctx(), 0.3),
                );
                // Vacuum: names in the words are swapped for their stand-ins.
                let shown = crate::vacuum::gate::text(&line.text);
                // A line filling word by word waits in the plain text colour
                // and takes the accent as it's sung.
                let sung = (lyrics.synced && lit > 0.0)
                    .then(|| sung_part(app, &lyrics, index, &shown, now.position_ms))
                    .flatten();
                let color = if sung.is_some() {
                    blend(quiet, palette.text, lit)
                } else if lyrics.synced {
                    blend(quiet, app.palette.accent, lit)
                } else {
                    palette.text
                };
                let grown = if lyrics.synced {
                    1.0 + (SUNG_LINE_GROWTH - 1.0) * lit
                } else {
                    1.0
                };
                // On its way between quiet and sung, a line is the nearer
                // size's letters scaled, never a size of its own.
                let (drawn, scale) = drawn_from(grown);
                let wrap = ui.available_width() / SUNG_LINE_GROWTH * drawn;
                let font = theme::bold(size * drawn);
                // A timed line with no words is the band playing on.
                let text = if line.text.is_empty() && lyrics.synced {
                    "\u{266a}"
                } else {
                    shown.as_ref()
                };
                // Untimed words have nowhere to jump to, but a click on them
                // is still on a line, so it must not reach the backdrop.
                let sense = Sense::click();
                let galley =
                    crate::bidi::layout(ui.painter(), text, font, color, wrap, usize::MAX, None);
                let galley = scaled(galley, scale);
                let center = ui.cursor().top() + galley.size().y * 0.5;
                let edge = ((center - viewport.top()).min(viewport.bottom() - center)
                    / (size * 2.0))
                    .clamp(0.0, 1.0);
                let response = ui
                    .scope(|ui| {
                        ui.multiply_opacity(edge * edge * (3.0 - 2.0 * edge));
                        let response = ui.add(egui::Label::new(galley.clone()).sense(sense));
                        if let Some(sung) = sung {
                            paint_sung(
                                ui.painter(),
                                response.rect.min,
                                &galley,
                                sung,
                                app.palette.accent.gamma_multiply(lit),
                            );
                            if is_active && now.playing && sung < text.chars().count() as f32 {
                                ui.ctx()
                                    .request_repaint_after(std::time::Duration::from_millis(33));
                            }
                        }
                        response
                    })
                    .inner;
                let rect = response.rect;
                if lyrics.synced
                    && response.clicked()
                    && let Some(at_ms) = line.at_ms
                {
                    app.actions.push(Action::Seek(at_ms));
                    app.actions.push(Action::FollowLyrics);
                }
                if is_active && follow {
                    show_sung_line(ui, rect, Some(animation));
                }
                ui.add_space(27.0);
            }
            // Words without timing can only be followed by the clock: sit
            // at the part of the text the song is probably at.
            if following && !lyrics.synced && now.duration_ms > 0 {
                let fraction =
                    (f64::from(now.position_ms) / f64::from(now.duration_ms)).clamp(0.0, 1.0);
                let content = ui.min_rect();
                let y = content.top() + content.height() * fraction as f32;
                ui.scroll_to_rect_animation(
                    egui::Rect::from_min_max(
                        egui::pos2(content.left(), y),
                        egui::pos2(content.right(), y + 1.0),
                    ),
                    Some(Align::Center),
                    animation,
                );
            }
            ui.add_space(below.max(60.0));
        });
    // Scrolling by hand means the reader wants to look elsewhere; the
    // Follow button in the header picks the song back up.
    if manual_scroll && app.lyrics_following {
        app.actions.push(Action::PauseLyricsFollow);
    }
    if now.playing
        && lyrics.synced
        && let Some(next) = lyrics
            .lines
            .iter()
            .filter_map(|line| line.at_ms)
            .find(|at| *at > now.position_ms)
    {
        ui.ctx()
            .request_repaint_after(std::time::Duration::from_millis(u64::from(
                next - now.position_ms,
            )));
    }
}

#[cfg(test)]
mod tests {
    use super::{fullscreen_content_width, lyrics_zoom_factor, preferred_backdrop_art};

    /// The fill covers the rows already sung and ends inside the character
    /// being sung.
    #[test]
    fn the_fill_ends_inside_the_character_being_sung() {
        let ctx = egui::Context::default();
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
            let galley = ui.fonts_mut(|fonts| {
                fonts.layout_job(egui::text::LayoutJob::simple(
                    "aaaa bbbb cccc".to_owned(),
                    egui::FontId::proportional(20.0),
                    egui::Color32::WHITE,
                    70.0,
                ))
            });
            assert!(galley.rows.len() > 1, "the words wrap");
            let at = egui::pos2(100.0, 50.0);
            assert!(super::sung_clips(&galley, at, 0.0).is_empty());
            let first = &galley.rows[0];
            let glyph = &first.row.glyphs[1];
            let half = super::sung_clips(&galley, at, 1.5);
            assert_eq!(half.len(), 1);
            let middle = at.x + first.pos.x + glyph.pos.x + glyph.advance_width * 0.5;
            assert!((half[0].right() - middle).abs() < 0.01, "{:?}", half[0]);
            let all = super::sung_clips(&galley, at, 14.0);
            assert_eq!(all.len(), galley.rows.len());
            for (clip, placed) in all.iter().zip(&galley.rows) {
                assert_eq!(clip.right(), placed.rect().right() + at.x);
                assert_eq!(clip.top(), placed.rect().top() + at.y);
            }
        });
        output.textures_delta.clear();
    }

    #[test]
    fn one_wheel_notch_sizes_the_lyrics_by_a_tenth() {
        let wheel = |unit, y: f32| egui::Event::MouseWheel {
            unit,
            delta: egui::vec2(0.0, y),
            modifiers: egui::Modifiers::CTRL,
            phase: egui::TouchPhase::Move,
        };
        let factor = |events: Vec<egui::Event>| lyrics_zoom_factor(&events);
        // Windows reports three lines a notch.
        let up = factor(vec![wheel(egui::MouseWheelUnit::Line, 3.0)]);
        assert!((up - 1.1).abs() < 1e-4, "{up}");
        let down = factor(vec![wheel(egui::MouseWheelUnit::Line, -3.0)]);
        assert!((down - 1.0 / 1.1).abs() < 1e-4, "{down}");
        let fine = factor(vec![wheel(egui::MouseWheelUnit::Point, 10.0)]);
        assert!(fine > 1.0 && fine < 1.03, "small touchpad steps stay small");
        assert_eq!(factor(vec![]), 1.0);
    }

    /// A line growing into the sung line is laid out at one of two sizes all
    /// the way, and scaled to the rest, so the font atlas is asked for two
    /// sizes however long the songs go on.
    #[test]
    fn a_growing_line_is_drawn_from_the_quiet_or_the_sung_letters() {
        let sung = super::SUNG_LINE_GROWTH;
        for step in 0..=300 {
            let grown = 1.0 + (sung - 1.0) * step as f32 / 300.0;
            let (drawn, scale) = super::drawn_from(grown);
            assert!(drawn == 1.0 || drawn == sung, "step {step}");
            assert!((drawn * scale - grown).abs() < 1e-6, "step {step}");
        }
        // At rest a line is its letters as they were drawn.
        assert_eq!(super::drawn_from(1.0), (1.0, 1.0));
        assert_eq!(super::drawn_from(sung), (sung, 1.0));
    }

    /// A lyric line laid out at `size` points.
    fn line(ui: &egui::Ui, size: f32) -> std::sync::Arc<egui::Galley> {
        line_of(ui, "Words of a song", size)
    }

    /// `text` as a lyric line laid out at `size` points.
    fn line_of(ui: &egui::Ui, text: &str, size: f32) -> std::sync::Arc<egui::Galley> {
        crate::bidi::layout(
            ui.painter(),
            text,
            crate::theme::bold(size),
            egui::Color32::WHITE,
            f32::INFINITY,
            usize::MAX,
            None,
        )
    }

    /// What the font atlas holds after a pass that draws `pass`.
    fn atlas_after(ctx: &egui::Context, pass: impl Fn(&egui::Ui)) -> egui::ColorImage {
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| pass(ui));
        output.textures_delta.clear();
        ctx.fonts(|fonts| fonts.image())
    }

    /// A scaled line takes the room of its size and is made of the letters
    /// already in the font atlas, where a line laid out at a size of its own
    /// adds its letters to it.
    #[test]
    fn a_scaled_line_adds_no_letters_to_the_font_atlas() {
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);
        // Fonts set on a context take effect from its next pass.
        ctx.run_ui(egui::RawInput::default(), |_| {})
            .textures_delta
            .clear();
        let before = atlas_after(&ctx, |ui| {
            let _galley = line(ui, 30.0);
        });
        let after = atlas_after(&ctx, |ui| {
            let size = line(ui, 30.0).size();
            for step in 1..=20 {
                let scale = 1.0 + 0.15 * step as f32 / 20.0;
                let grown = super::scaled(line(ui, 30.0), scale).size();
                assert!((grown.x - size.x * scale).abs() < 0.01, "step {step}");
                assert!((grown.y - size.y * scale).abs() < 0.01, "step {step}");
            }
        });
        assert!(before == after, "a scaled line added letters");
        let resized = atlas_after(&ctx, |ui| {
            let _galley = line(ui, 31.5);
        });
        assert!(after != resized, "a size of its own adds its letters");
    }

    /// Whether every letter `galley` draws has its middle inside the span
    /// its glyph says it takes.
    fn letters_in_place(galley: &egui::Galley) -> bool {
        galley.rows.iter().all(|placed| {
            let row = &placed.row;
            row.glyphs.iter().all(|glyph| {
                if glyph.uv_rect.is_nothing() {
                    return true;
                }
                let first = glyph.first_vertex as usize;
                let quad = &row.visuals.mesh.vertices[first..first + 4];
                let middle = quad.iter().map(|vertex| vertex.pos.x).sum::<f32>() / 4.0;
                (glyph.pos.x..=glyph.max_x()).contains(&middle)
            })
        })
    }

    /// A scaled line's glyphs say where its letters now are. An emoji's
    /// picture is painted from its glyph, so on a growing line it would
    /// otherwise stay where the emoji was laid out, off its place by more
    /// the further along the line it is.
    #[test]
    fn a_scaled_line_keeps_each_glyph_under_its_letter() {
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);
        // Fonts set on a context take effect from its next pass.
        ctx.run_ui(egui::RawInput::default(), |_| {})
            .textures_delta
            .clear();
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
            let text = "Words of a song that goes on \u{1F600} and on";
            let laid_out = line_of(ui, text, 30.0);
            assert!(letters_in_place(&laid_out), "as laid out");
            for scale in [0.935, 1.05, 1.075] {
                let scaled = super::scaled(laid_out.clone(), scale);
                assert!(letters_in_place(&scaled), "scaled by {scale}");
            }
        });
        output.textures_delta.clear();
    }

    /// The backdrop is one layer as dark as the three it was: the art at 180
    /// of 255, under black at 120, under a gradient to black that reached 95
    /// at the bottom. Without art the same black lies over the bare window.
    #[test]
    fn the_backdrop_is_one_layer_as_dark_as_the_three_it_was() {
        let veiled = 1.0 - 120.0 / 255.0;
        let shaded = veiled * (1.0 - 95.0 / 255.0);
        let (tint, veil) = super::backdrop_layers(Some(true));
        let art = |light: f32| (180.0 * light).round() as u8;
        assert_eq!(tint, Some([art(veiled), art(shaded)]));
        assert_eq!(tint, Some([95, 60]));
        assert_eq!(veil, None, "art that fills its picture needs no black");
        assert_eq!(super::backdrop_layers(None), (None, Some([120, 170])));
    }

    /// A cover with see-through parts shows the window through them, and
    /// only black over the whole view darkens that. So it is the art at 180
    /// under the two blacks as one, which leaves the art as dark as before.
    #[test]
    fn a_see_through_cover_keeps_the_black_over_it() {
        let (tint, veil) = super::backdrop_layers(Some(false));
        assert_eq!(tint, Some([180, 180]));
        assert_eq!(veil, Some([120, 170]));
        let under = |veil: u8| (180.0 * (1.0 - f32::from(veil) / 255.0)).round() as u8;
        let (whole, _) = super::backdrop_layers(Some(true));
        assert_eq!(whole, Some([under(120), under(170)]));
    }

    #[test]
    fn fullscreen_backdrop_prefers_small_art_with_large_art_as_fallback() {
        let small = "small".to_string();
        let large = "large".to_string();
        assert_eq!(
            preferred_backdrop_art(Some(small.clone()), Some(large.clone())),
            Some(small)
        );
        assert_eq!(
            preferred_backdrop_art(None, Some(large.clone())),
            Some(large)
        );
        assert_eq!(preferred_backdrop_art(None, None), None);
    }

    #[test]
    fn fullscreen_content_width_never_inverts_a_narrow_viewport() {
        for viewport_width in [0.0, 24.0, 47.0, 48.0, 64.0, 760.0, 2_000.0] {
            let width = fullscreen_content_width(viewport_width);
            assert!(width >= 0.0);
            assert!(width <= (viewport_width - 48.0).max(0.0));
        }
        assert_eq!(fullscreen_content_width(47.0), 0.0);
        assert_eq!(fullscreen_content_width(2_000.0), 960.0);
    }

    /// A white picture ends up as dark as the dimmed art, and full white
    /// words on it above WCAG's 7:1.
    #[test]
    fn white_is_dimmed_until_the_words_read_on_it() {
        let dim = super::backdrop_dim(1.0);
        let linear = |value: f32| ((value + 0.055) / 1.055).powf(2.4);
        let contrast = 1.05 / (linear(dim) + 0.05);
        assert!(contrast >= 7.0, "{contrast}");
    }

    #[test]
    fn a_dark_picture_is_dimmed_less_but_never_left_alone() {
        assert!(super::backdrop_dim(0.1) > super::backdrop_dim(1.0));
        assert!(super::backdrop_dim(0.0) <= 0.32);
    }
}
