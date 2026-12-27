//! The phone's Now Playing sheet: tapping the song in the player bar opens
//! it over the whole screen, as phone players do. A large cover, the song
//! and its heart, the seek bar, the play buttons, and a row with the
//! devices, the sleep timer, the lyrics and the queue. Back, the chevron at
//! its top or a swipe down closes it.

use egui::{Align, Color32, Layout, Rect, Sense, UiBuilder, Vec2, pos2, vec2};

use crate::app::{App, NowPlaying};
use crate::i18n::gettext;
use crate::model::{Action, Page};
use crate::theme::{self, Icon};
use crate::ui::player_bar;

/// The room kept at the sheet's sides.
const SIDE: f32 = 24.0;
/// The play buttons' size, times theirs in the bar.
const TRANSPORT_SCALE: f32 = 1.35;
/// A tile's side in the row at the bottom.
const TILE: f32 = 44.0;
/// How far a swipe down goes, or how fast, before the sheet closes.
const CLOSE_DISTANCE: f32 = 96.0;
const CLOSE_SPEED: f32 = 400.0;
const DRAG: &str = "now-playing-sheet-drag";

/// Where the sheet's parts go in `rect`: the cover as large as leaves room
/// for the rest below it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct SheetLayout {
    pub close: Rect,
    pub cover: Rect,
    pub title: Rect,
    pub heart: Rect,
    pub artists: Rect,
    pub seek: Rect,
    pub transport: egui::Pos2,
    pub tiles: Rect,
}

/// The heights of what goes under the cover, top to bottom, with the gaps.
const UNDER_COVER: f32 = 24.0 + 30.0 + 4.0 + 22.0 + 20.0 + 36.0 + 24.0 + 62.0 + 28.0 + TILE + 16.0;

pub(crate) fn layout(rect: Rect) -> SheetLayout {
    let inner = rect.shrink2(vec2(SIDE, 0.0));
    let close = Rect::from_min_size(
        pos2(inner.left() - 8.0, rect.top() + 8.0),
        Vec2::splat(44.0),
    );
    let top = close.bottom() + 12.0;
    let side = (inner.width())
        .min(rect.bottom() - top - UNDER_COVER)
        .max(96.0);
    let cover = Rect::from_min_size(pos2(inner.center().x - side / 2.0, top), Vec2::splat(side));
    let title_top = cover.bottom() + 24.0;
    let heart = Rect::from_min_size(
        pos2(inner.right() - 40.0, title_top - 5.0),
        Vec2::splat(40.0),
    );
    let title = Rect::from_min_max(
        pos2(inner.left(), title_top),
        pos2(heart.left() - 8.0, title_top + 30.0),
    );
    let artists = Rect::from_min_max(
        pos2(inner.left(), title.bottom() + 4.0),
        pos2(heart.left() - 8.0, title.bottom() + 26.0),
    );
    let seek = Rect::from_min_max(
        pos2(inner.left(), artists.bottom() + 20.0),
        pos2(inner.right(), artists.bottom() + 56.0),
    );
    let transport = pos2(inner.center().x, seek.bottom() + 24.0 + 31.0);
    let tiles_top = (transport.y + 31.0 + 28.0).max(rect.bottom() - 16.0 - TILE - 8.0);
    let tiles = Rect::from_min_max(
        pos2(inner.left(), tiles_top.min(rect.bottom() - TILE - 8.0)),
        pos2(
            inner.right(),
            tiles_top.min(rect.bottom() - TILE - 8.0) + TILE,
        ),
    );
    SheetLayout {
        close,
        cover,
        title,
        heart,
        artists,
        seek,
        transport,
        tiles,
    }
}

/// Draws the sheet over the whole screen, in the bar's colours.
pub fn show(app: &mut App, ui: &mut egui::Ui) {
    let (fill, song) = player_bar::colours(app, ui.ctx());
    let theme = app.palette;
    if let Some(song) = song {
        app.palette = song;
    }
    egui::CentralPanel::default()
        .frame(egui::Frame::new().fill(crate::ui::blend(theme.window, fill, 0.6)))
        .show(ui, |ui| sheet(app, ui, fill));
    app.palette = theme;
}

fn sheet(app: &mut App, ui: &mut egui::Ui, fill: Color32) {
    let rect = ui.max_rect();
    let parts = layout(rect);
    let palette = app.palette;
    let locale = app.locale;
    let now = app.now_playing_shown();

    // A swipe down anywhere the buttons don't take closes it. Added first,
    // so the buttons over it get their taps.
    let drag = ui.interact(rect, egui::Id::new(DRAG), Sense::drag());
    // Read before `data_mut`: `drag_delta` reads the input, and the
    // context is locked inside `data_mut`.
    let delta = if drag.dragged() {
        drag.drag_delta().y
    } else {
        0.0
    };
    let pulled = ui.ctx().data_mut(|data| {
        let pulled = data.get_temp_mut_or_default::<f32>(egui::Id::new(DRAG));
        *pulled += delta;
        *pulled
    });
    if drag.drag_stopped() {
        let speed = ui.input(|input| input.pointer.velocity().y);
        if closes(pulled, speed) {
            app.now_playing_sheet = false;
        }
        ui.ctx()
            .data_mut(|data| data.remove_temp::<f32>(egui::Id::new(DRAG)));
    }

    let mut cell = ui.new_child(
        UiBuilder::new()
            .max_rect(parts.close)
            .layout(Layout::centered_and_justified(egui::Direction::LeftToRight)),
    );
    if theme::icon_button(
        &mut cell,
        Icon::ChevronDown,
        26.0,
        palette.secondary,
        palette.text,
        &gettext(locale, "Close"),
    )
    .clicked()
    {
        app.now_playing_sheet = false;
    }

    let Some(now) = now else {
        crate::ui::widgets::paint_cover(ui, &palette, None, parts.cover, 12.0, Icon::Music, None);
        let mut text = ui.new_child(UiBuilder::new().max_rect(parts.title.union(parts.artists)));
        theme::text(
            &mut text,
            gettext(locale, "Nothing playing"),
            theme::medium(20.0),
            palette.secondary,
        );
        return;
    };

    crate::ui::widgets::playing_cover(
        ui,
        &palette,
        app.backend.art(),
        "now-playing-sheet",
        app.small_art(&now, parts.cover.width()),
        parts.cover,
        12.0,
    );

    words(app, ui, &now, &parts);
    if !now.is_episode {
        let song = app.now_playing_item();
        player_bar::heart(app, ui, &now, song.as_ref(), parts.heart, 24.0);
    }

    let veil = (ui.painter().add(egui::Shape::Noop), fill);
    player_bar::progress(app, ui, Some(&now), parts.seek, false, veil);
    player_bar::transport_buttons(app, ui, Some(&now), parts.transport, TRANSPORT_SCALE);
    tiles(app, ui, &now, parts.tiles);
}

/// Whether a swipe down `pulled` this far, let go at `speed`, closes it.
fn closes(pulled: f32, speed: f32) -> bool {
    pulled > CLOSE_DISTANCE || (pulled > 0.0 && speed > CLOSE_SPEED)
}

/// The song's name, which opens its album, and its artists, each opening
/// theirs. Either closes the sheet on the way.
fn words(app: &mut App, ui: &mut egui::Ui, now: &NowPlaying, parts: &SheetLayout) {
    let palette = app.palette;
    let mut title = ui.new_child(
        UiBuilder::new()
            .max_rect(parts.title)
            .layout(Layout::left_to_right(Align::Center)),
    );
    let response = theme::link(&mut title, &now.title, theme::bold(22.0), palette.text);
    if response.clicked() {
        let page = now
            .album_id
            .clone()
            .map(Page::Album)
            .or_else(|| now.show_id.clone().map(Page::Show));
        if let Some(page) = page {
            app.actions.push(Action::Open(page));
            app.now_playing_sheet = false;
        }
    }
    let mut line = ui.new_child(
        UiBuilder::new()
            .max_rect(parts.artists)
            .layout(Layout::left_to_right(Align::Center)),
    );
    line.spacing_mut().item_spacing.x = 0.0;
    if now.artists.is_empty() {
        theme::text(
            &mut line,
            &now.subtitle,
            theme::regular(16.0),
            palette.secondary,
        );
    }
    for (i, artist) in now.artists.iter().enumerate() {
        if i > 0 {
            theme::text(&mut line, ", ", theme::regular(16.0), palette.secondary);
        }
        let response = if artist.id.is_some() {
            theme::link(
                &mut line,
                &artist.name,
                theme::regular(16.0),
                palette.secondary,
            )
        } else {
            theme::text(
                &mut line,
                &artist.name,
                theme::regular(16.0),
                palette.secondary,
            )
        };
        if response.clicked()
            && let Some(id) = &artist.id
        {
            app.actions.push(Action::Open(Page::Artist(id.clone())));
            app.now_playing_sheet = false;
        }
    }
}

/// The devices, the sleep timer, the lyrics and the queue, spread across
/// `row`. The devices, lyrics and queue are panes on a phone: their tiles
/// close the sheet and bring the pane.
fn tiles(app: &mut App, ui: &mut egui::Ui, now: &NowPlaying, row: Rect) {
    let palette = app.palette;
    let locale = app.locale;
    let lyrics = super::panes::shown(app, "lyrics");
    let queue = super::panes::shown(app, "queue");
    let count = 2 + usize::from(lyrics) + usize::from(queue);
    let step = row.width() / count as f32;
    let mut slots = (0..count).map(|i| {
        Rect::from_center_size(
            pos2(row.left() + step * (i as f32 + 0.5), row.center().y),
            Vec2::splat(TILE),
        )
    });
    let cell = |ui: &mut egui::Ui, rect: Option<Rect>| {
        ui.new_child(
            UiBuilder::new()
                .max_rect(rect.unwrap_or(row))
                .layout(Layout::centered_and_justified(egui::Direction::LeftToRight)),
        )
    };

    let before = app.actions.len();
    let mut devices = cell(ui, slots.next());
    player_bar::device_tile(app, &mut devices, Some(now), TILE);
    if app.actions.len() > before {
        app.now_playing_sheet = false;
    }
    let mut sleep = cell(ui, slots.next());
    player_bar::sleep_tile(app, &mut sleep, TILE);
    for (shown, key, icon, name) in [
        (lyrics, "lyrics", Icon::Mic, gettext(locale, "Lyrics")),
        (queue, "queue", Icon::ListVideo, gettext(locale, "Queue")),
    ] {
        if !shown {
            continue;
        }
        let mut tile = cell(ui, slots.next());
        if theme::tile_button(&mut tile, &palette, icon, TILE, theme::Tile::Off, &name).clicked() {
            super::panes::bring_soon(ui.ctx(), key);
            app.now_playing_sheet = false;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_sheet_fits_a_phone_and_nothing_overlaps() {
        for size in [vec2(360.0, 640.0), vec2(412.0, 915.0), vec2(800.0, 1280.0)] {
            let rect = Rect::from_min_size(egui::Pos2::ZERO, size);
            let parts = layout(rect);
            assert!(rect.contains_rect(parts.cover), "{size:?}");
            assert!(rect.contains_rect(parts.tiles), "{size:?}");
            assert!(parts.cover.width() >= 96.0, "{size:?}");
            assert!(parts.cover.bottom() < parts.title.top(), "{size:?}");
            assert!(parts.title.right() <= parts.heart.left(), "{size:?}");
            assert!(parts.artists.bottom() < parts.seek.top(), "{size:?}");
            let transport_top = parts.transport.y - 31.0;
            assert!(parts.seek.bottom() < transport_top, "{size:?}");
            assert!(parts.transport.y + 31.0 < parts.tiles.top(), "{size:?}");
            // The play buttons fit across, at their larger size.
            assert!(
                player_bar::transport_width() * TRANSPORT_SCALE <= size.x - 2.0 * SIDE,
                "{size:?}"
            );
        }
    }

    #[test]
    fn a_swipe_down_closes_it_and_a_small_one_does_not() {
        assert!(closes(CLOSE_DISTANCE + 1.0, 0.0));
        assert!(closes(20.0, CLOSE_SPEED + 1.0));
        assert!(!closes(20.0, 50.0));
        // Upwards, however fast, leaves it open.
        assert!(!closes(-200.0, CLOSE_SPEED + 100.0));
    }

    /// A real swipe through egui, frame by frame. It once locked the
    /// context inside itself and froze the app, so it runs on its own
    /// thread and fails, rather than hangs, if that comes back.
    #[test]
    fn swiping_the_sheet_down_closes_it_without_freezing() {
        let (done, finished) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let root = std::env::temp_dir().join(format!(
                "spotifast-sheet-test-{}-{}",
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
            app.now_playing_sheet = true;
            let ctx = egui::Context::default();
            crate::theme::install(&ctx);
            let press = |pressed: bool, at: egui::Pos2| egui::Event::PointerButton {
                pos: at,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: egui::Modifiers::NONE,
            };
            let start = egui::pos2(200.0, 300.0);
            // egui finds what was pressed among the last frame's widgets,
            // so the sheet is drawn once before the finger lands.
            let mut frames = vec![
                vec![egui::Event::PointerMoved(start)],
                vec![press(true, start)],
            ];
            for step in 1..=10 {
                frames.push(vec![egui::Event::PointerMoved(
                    start + vec2(0.0, 30.0 * step as f32),
                )]);
            }
            frames.push(vec![press(false, start + vec2(0.0, 300.0))]);
            frames.push(Vec::new());
            for (index, events) in frames.into_iter().enumerate() {
                let mut output = ctx.run_ui(
                    egui::RawInput {
                        screen_rect: Some(Rect::from_min_size(
                            egui::Pos2::ZERO,
                            vec2(412.0, 915.0),
                        )),
                        time: Some(index as f64 / 60.0),
                        events,
                        ..Default::default()
                    },
                    |ui| show(&mut app, ui),
                );
                output.textures_delta.clear();
            }
            let _ = done.send(app.now_playing_sheet);
        });
        let open = finished
            .recv_timeout(std::time::Duration::from_secs(60))
            .expect("the sheet froze while being swiped");
        assert!(!open, "a long swipe down closes the sheet");
    }
}
