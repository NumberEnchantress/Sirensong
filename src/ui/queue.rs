//! The playback queue, as a page or as a side panel.

use std::sync::Arc;

use egui::{Align, Frame, Layout, Margin, Rect, UiBuilder};

use crate::api::models::PlayableItem;
use crate::app::App;
use crate::i18n::{Locale, gettext};
use crate::model::{Action, DragTrack, Loadable, QueueTab, RowContext};
use crate::theme::{self, Icon};

use super::widgets::{self, TrackRow};

pub fn page(app: &mut App, ui: &mut egui::Ui) {
    let palette = app.palette;
    ui.add_space(8.0);
    // The queue refreshes on track changes, additions, and while visible.
    let offer_save = !app.queue_playlist_uris().is_empty();
    ui.horizontal(|ui| {
        theme::text(
            ui,
            gettext(app.locale, "Queue"),
            theme::bold(28.0),
            palette.text,
        );
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if save_button(ui, &palette, offer_save, app.locale) {
                app.actions.push(Action::SaveQueueAsPlaylist);
            }
        });
    });
    ui.add_space(12.0);
    contents(app, ui, false, false, true);
}

/// How narrow the Queue panel can be dragged: a column of covers, which is
/// what its rows show below [`widgets::COVERS_ONLY_BELOW`].
pub(crate) const QUEUE_NARROWEST: f32 = 88.0;

/// Whether the queue's column is narrow enough to show its songs' covers
/// alone, without its headings.
fn covers_only(ui: &egui::Ui) -> bool {
    ui.available_width() < widgets::COVERS_ONLY_BELOW
}

/// A gap with a faint line in place of a heading, for a column of covers.
fn heading_rule(ui: &mut egui::Ui, palette: &theme::Palette) {
    ui.add_space(4.0);
    ui.painter().hline(
        ui.max_rect().x_range().shrink(6.0),
        ui.cursor().top(),
        egui::Stroke::new(1.0, palette.outline),
    );
    ui.add_space(6.0);
}

pub fn side_panel(app: &mut App, ui: &mut egui::Ui) {
    let palette = app.palette;
    let fit = super::yielding_panel(
        ui.ctx(),
        "queue-panel",
        QUEUE_NARROWEST..=560.0,
        app.settings.queue_width,
        ui.available_width()
            - super::PAGE_MIN_WIDTH
            - super::room_for_later_panels(app, crate::settings::SidePanel::Queue),
    );
    let panel = super::side_panel_at(app, crate::settings::SidePanel::Queue)
        .resizable(true)
        .default_size(app.settings.queue_width)
        .size_range(fit.range.clone())
        .show_separator_line(false)
        .frame(
            Frame::new()
                .fill(palette.panel)
                .inner_margin(Margin::symmetric(12, 12)),
        );
    let response = panel.show(ui, |ui| {
        // Measure buttons first and give the remaining width to the chips.
        // Without `shrink_left`, wrapped chips can overlap the close button.
        let tab = app.queue_tab;
        let offer_save = tab != QueueTab::Recents && !app.queue_playlist_uris().is_empty();
        let mut picked = None;
        let mut close = false;
        let mut save = false;
        // Narrowed to a column of covers, the panel keeps only its close
        // button above them.
        if covers_only(ui) {
            ui.vertical_centered(|ui| {
                close = theme::icon_button(
                    ui,
                    Icon::X,
                    18.0,
                    palette.secondary,
                    palette.text,
                    &gettext(app.locale, "Close"),
                )
                .clicked();
            });
        } else {
            egui::Sides::new().shrink_left().show(
                ui,
                |ui| {
                    ui.add_space(4.0);
                    picked = widgets::chips(
                        ui,
                        &palette,
                        &[
                            (QueueTab::Queue, &gettext(app.locale, "Queue")),
                            (QueueTab::Recents, &gettext(app.locale, "Recent")),
                            // Translators: The queue panel's choice showing the queue and recent plays together, the playing song between them.
                            (QueueTab::Both, &gettext(app.locale, "Both")),
                        ],
                        tab,
                    );
                },
                |ui| {
                    // A phone's pane is left by swiping, not closed.
                    close = !super::phone::panes::enabled()
                        && theme::icon_button(
                            ui,
                            Icon::X,
                            18.0,
                            palette.secondary,
                            palette.text,
                            &gettext(app.locale, "Close"),
                        )
                        .clicked();
                    save = save_button(ui, &palette, offer_save, app.locale);
                },
            );
        }
        if let Some(tab) = picked {
            app.actions.push(Action::SetQueueTab(tab));
        }
        if close {
            app.actions.push(Action::ToggleQueuePanel);
        }
        if save {
            app.actions.push(Action::SaveQueueAsPlaylist);
        }
        ui.add_space(8.0);
        // Lazy load recents when tab becomes visible.
        if app.queue_tab != QueueTab::Queue
            && !app.recents.loading
            && !app.recents.complete
            && app.recents.items.is_empty()
            && app.recents.error.is_none()
        {
            app.actions.push(Action::LoadMoreRecents);
        }
        pane(app, ui, "queue-panel-scroll");
    });
    let width = response.response.rect.width();
    // Adopt the drawn width only from the person's own drag. The panel
    // also draws clamped copies of widths chosen elsewhere (the
    // fullscreen column shares this setting below the panel minimum),
    // and those must never overwrite the remembered width.
    if (width - app.settings.queue_width).abs() > 1.0
        && super::panel_dragged(ui.ctx(), "queue-panel")
    {
        app.settings.queue_width = width;
        app.actions.push(Action::SettingsChanged);
    }
}

/// Fullscreen queue column width bounds, shared with the lyrics layout
/// so both agree without duplicating numbers.
pub(crate) const FULLSCREEN_COLUMN_MIN: f32 = 240.0;
pub(crate) const FULLSCREEN_COLUMN_MAX: f32 = 380.0;

/// The column width a drag gesture works from: the drawn width, not the
/// saved one. The saved side-panel width can sit outside this column's
/// range, and starting there would swallow the first movement back
/// inside it.
pub(crate) fn fullscreen_column_drag_width(saved: f32, delta_x: f32) -> f32 {
    let drawn = saved.clamp(FULLSCREEN_COLUMN_MIN, FULLSCREEN_COLUMN_MAX);
    (drawn - delta_x).clamp(FULLSCREEN_COLUMN_MIN, FULLSCREEN_COLUMN_MAX)
}

/// The queue as the right column of lyrics fullscreen: the same rows as
/// the side panel, without the resizable panel chrome. The caller provides
/// the rect; everything here draws inside it.
pub fn fullscreen_column(app: &mut App, ui: &mut egui::Ui) {
    let palette = app.palette;
    // Drag strip on the column's left edge: same persisted width the side
    // panel uses, so both follow each resize. Explicit id, stable across
    // frames for the whole drag gesture.
    let strip = egui::Rect::from_min_size(
        egui::pos2(ui.max_rect().left() - 4.0, ui.max_rect().top()),
        egui::vec2(8.0, ui.max_rect().height()),
    );
    let grip = ui.interact(
        strip,
        egui::Id::new("queue-column-resize"),
        egui::Sense::drag(),
    );
    if grip.hovered() || grip.dragged() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeColumn);
    }
    // Gutter between the divider and the content, mirroring the side
    // panel's frame margin, so headings never touch the edge.
    let mut inner = ui.new_child(UiBuilder::new().max_rect(Rect::from_min_max(
        egui::pos2(ui.max_rect().left() + 12.0, ui.max_rect().top()),
        ui.max_rect().max,
    )));
    let ui = &mut inner;
    // The handle stays invisible until hovered, then fades a slim edge in:
    // the theme text color, so it reads white on dark and black on bright.
    let show = ui.ctx().animate_value_with_time(
        egui::Id::new("queue-column-edge"),
        if grip.hovered() || grip.dragged() {
            1.0
        } else {
            0.0
        },
        0.15,
    );
    if show > 0.0 {
        ui.painter().vline(
            strip.center().x,
            strip.y_range(),
            egui::Stroke::new(1.0, palette.text.linear_multiply(show)),
        );
    }
    if grip.dragged() {
        let width = fullscreen_column_drag_width(app.settings.queue_width, grip.drag_delta().x);
        if (width - app.settings.queue_width).abs() > 0.5 {
            app.settings.queue_width = width;
            app.actions.push(Action::SettingsChanged);
        }
    }
    let tab = app.queue_tab;
    let offer_save = tab != QueueTab::Recents && !app.queue_playlist_uris().is_empty();
    let mut picked = None;
    let mut close = false;
    let mut save = false;
    egui::Sides::new().shrink_left().show(
        ui,
        |ui| {
            ui.add_space(4.0);
            picked = widgets::chips(
                ui,
                &palette,
                &[
                    (QueueTab::Queue, &gettext(app.locale, "Queue")),
                    (QueueTab::Recents, &gettext(app.locale, "Recent")),
                    // Translators: The queue panel's choice showing the queue and recent plays together, the playing song between them.
                    (QueueTab::Both, &gettext(app.locale, "Both")),
                ],
                tab,
            );
        },
        |ui| {
            close = theme::icon_button(
                ui,
                Icon::X,
                18.0,
                palette.secondary,
                palette.text,
                &gettext(app.locale, "Close"),
            )
            .clicked();
            save = save_button(ui, &palette, offer_save, app.locale);
        },
    );
    if let Some(tab) = picked {
        app.actions.push(Action::SetQueueTab(tab));
    }
    if close {
        app.actions.push(Action::ToggleQueuePanel);
    }
    if save {
        app.actions.push(Action::SaveQueueAsPlaylist);
    }
    ui.add_space(8.0);
    // Lazy load recents when tab becomes visible.
    if app.queue_tab != QueueTab::Queue
        && !app.recents.loading
        && !app.recents.complete
        && app.recents.items.is_empty()
        && app.recents.error.is_none()
    {
        app.actions.push(Action::LoadMoreRecents);
    }
    pane(app, ui, "queue-fullscreen-scroll");
}

/// The queue panel's rows, scrolled, in the order its tab and
/// [`crate::settings::Settings::queue_flipped`] give them. Play runs down
/// the panel unless flipped: in Queue the playing song sits at the bottom
/// with what comes next above it, the next song nearest; in Recent it sits
/// on top with what played below it, newest first; in Both it sits in the
/// middle, what comes next above and what played below. Flipped, each is
/// the other way up. Each tab, either way up, keeps its own scroll, and one
/// with the song at the bottom starts scrolled to it and stays there.
fn pane(app: &mut App, ui: &mut egui::Ui, salt: &str) {
    let tab = app.queue_tab;
    let flipped = app.settings.queue_flipped;
    let at_bottom = match tab {
        QueueTab::Queue => !flipped,
        QueueTab::Recents => flipped,
        QueueTab::Both => false,
    };
    crate::autoscroll::show(
        ui,
        egui::ScrollArea::vertical()
            .id_salt((salt, tab.encode(), flipped))
            .auto_shrink([false, false])
            .stick_to_bottom(at_bottom)
            // Keep rows and headings clear of the scroll bar.
            .content_margin(egui::Margin {
                left: 0,
                right: 12,
                top: 0,
                bottom: 0,
            }),
        egui::Vec2b::new(false, true),
        |ui| match (tab, flipped) {
            (QueueTab::Queue, _) => contents(app, ui, true, !flipped, true),
            (QueueTab::Recents, false) => {
                if now_block(app, ui, true).is_some() {
                    ui.add_space(SECTION_GAP);
                }
                recents_contents(app, ui, false);
            }
            (QueueTab::Recents, true) => {
                recents_contents(app, ui, true);
                ui.add_space(SECTION_GAP);
                now_block(app, ui, true);
            }
            (QueueTab::Both, _) => {
                // Each list in its own id space: both number their rows
                // from nought.
                let queue = |app: &mut App, ui: &mut egui::Ui, upward| {
                    ui.push_id("both-queue", |ui| contents(app, ui, true, upward, false));
                };
                let recents = |app: &mut App, ui: &mut egui::Ui, upward| {
                    recents_heading(app, ui);
                    ui.push_id("both-recents", |ui| recents_contents(app, ui, upward));
                };
                // The queue read upward ends in a gap of its own.
                if flipped {
                    recents(app, ui, true);
                    ui.add_space(SECTION_GAP);
                } else {
                    queue(app, ui, true);
                }
                if let Some(rect) = now_block(app, ui, true) {
                    centre_on_change(app, ui, rect);
                }
                ui.add_space(SECTION_GAP);
                if flipped {
                    queue(app, ui, false);
                } else {
                    recents(app, ui, false);
                }
            }
        },
    );
}

/// What played, named in Both, where it shares the panel with the queue.
fn recents_heading(app: &App, ui: &mut egui::Ui) {
    let palette = app.palette;
    if covers_only(ui) {
        heading_rule(ui, &palette);
    } else {
        theme::text(
            ui,
            gettext(
                app.locale,
                // Translators: Heading over the songs played before the current one, in the queue panel.
                "Played before",
            ),
            theme::semibold(14.0),
            palette.text,
        );
        ui.add_space(4.0);
    }
}

/// In Both, scrolls the playing song to the middle of the panel when the
/// song changes, or the panel opens, turns to Both or the other way up;
/// between those the panel scrolls freely. A new song glides there; a
/// panel just shown starts there.
fn centre_on_change(app: &App, ui: &mut egui::Ui, rect: Rect) {
    let key = egui::Id::new("queue-both-centred");
    let now = egui::Id::new((
        app.now_playing_shown().map(|now| now.uri),
        app.settings.queue_flipped,
    ));
    let pass = ui.ctx().cumulative_pass_nr();
    let was = ui.data(|data| data.get_temp::<(egui::Id, u64)>(key));
    let shown_before = was.is_some_and(|(_, last)| last + 1 == pass);
    if !shown_before || was.map(|(id, _)| id) != Some(now) {
        if shown_before {
            ui.scroll_to_rect(rect, Some(Align::Center));
        } else {
            ui.scroll_to_rect_animation(
                rect,
                Some(Align::Center),
                egui::style::ScrollAnimation::none(),
            );
        }
    }
    ui.data_mut(|data| data.insert_temp(key, (now, pass)));
}

/// Saves the current and upcoming queue as a playlist.
fn save_button(
    ui: &mut egui::Ui,
    palette: &crate::theme::Palette,
    offer: bool,
    locale: Locale,
) -> bool {
    offer
        && theme::icon_button(
            ui,
            Icon::ListPlus,
            18.0,
            palette.secondary,
            palette.text,
            &gettext(locale, "Save as a playlist"),
        )
        .clicked()
}

/// Clears manual rows from the active local queue.
fn clear_button(app: &mut App, ui: &mut egui::Ui) {
    if !app.can_clear_queue() {
        return;
    }
    let palette = app.palette;
    if theme::icon_button(
        ui,
        Icon::Trash,
        18.0,
        palette.secondary,
        palette.text,
        &gettext(app.locale, "Clear queue"),
    )
    .clicked()
    {
        app.actions.push(Action::ClearQueue);
    }
}

/// A song was dropped on the queue this frame: the primary button was
/// released while a drag was over the given rect.
fn queue_drop(ui: &egui::Ui, rect: egui::Rect) -> Option<Arc<DragTrack>> {
    if ui.rect_contains_pointer(rect)
        && ui.input(|input| input.pointer.button_released(egui::PointerButton::Primary))
    {
        egui::DragAndDrop::take_payload::<DragTrack>(ui.ctx())
    } else {
        None
    }
}

/// Space below the now-playing row and below Playing next, before the next
/// section's heading.
const SECTION_GAP: f32 = 14.0;

/// The queue's rows: the playing song, the user's own Playing next and the
/// context's Next up. Read `upward`, they run the other way: Next up on
/// top, the furthest first, then Playing next, the next song nearest the
/// playing one at the bottom. `current` also draws the playing song.
fn contents(app: &mut App, ui: &mut egui::Ui, compact: bool, upward: bool, current: bool) {
    let palette = app.palette;
    // Neither the Web API nor librespot can reorder or insert into a live
    // remote queue, so without local playback active every drop just
    // appends, same as the "Add to queue" menu item.
    let reorderable = app.queue_locally_reorderable();
    if !reorderable && let Some(track) = queue_drop(ui, ui.clip_rect()) {
        app.actions.push(Action::QueueMany {
            songs: track
                .items
                .iter()
                .map(|item| (item.uri().to_string(), item.name().to_string()))
                .collect(),
        });
    }
    if app.game_hides_queue() {
        // The queue holds the game's next songs, by name.
        theme::text(
            ui,
            gettext(
                app.locale,
                "The queue is hidden while the guessing game plays.",
            ),
            theme::regular(13.0),
            palette.secondary,
        );
        return;
    }
    match &app.queue {
        Loadable::Loaded(_) => {}
        Loadable::Loading | Loadable::NotLoaded => {
            widgets::loading_row(ui, &palette, app.locale);
            return;
        }
        Loadable::Failed(error) => {
            let error = error.clone();
            widgets::error_row(ui, app, &error, Some(crate::model::Page::Queue));
            return;
        }
    };
    if current && !upward && now_block(app, ui, compact).is_some() {
        ui.add_space(SECTION_GAP);
    }
    if queue_is_empty(app) {
        // Nothing queued at all yet: the only slot a drop could land on is
        // the first one.
        if reorderable && let Some(track) = queue_drop(ui, ui.clip_rect()) {
            app.actions.push(Action::InsertInQueue {
                items: track.items.clone(),
                position: 0,
            });
        }
        widgets::empty_state(
            ui,
            &palette,
            Icon::ListVideo,
            &gettext(app.locale, "Nothing queued"),
            &gettext(app.locale, "Queued songs appear here."),
        );
        if current && upward {
            ui.add_space(SECTION_GAP);
            now_block(app, ui, compact);
        }
        return;
    }
    if upward {
        next_up(app, ui, compact, true);
        playing_next(app, ui, compact, true);
        if current {
            now_block(app, ui, compact);
        }
    } else {
        playing_next(app, ui, compact, false);
        next_up(app, ui, compact, false);
    }
}

/// Where the songs come from and the song playing, from the player first
/// because the Web API can lag after a skip. Its rect, if a song plays.
fn now_block(app: &mut App, ui: &mut egui::Ui, compact: bool) -> Option<Rect> {
    let palette = app.palette;
    let now = app.now_playing_shown();
    let current: Option<PlayableItem> = match &now {
        Some(now) => app
            .queue
            .get()
            .and_then(|queue| queue.currently_playing.clone())
            .filter(|item| item.uri() == now.uri)
            .or_else(|| app.now_playing_item()),
        None => app
            .queue
            .get()
            .and_then(|queue| queue.currently_playing.clone()),
    };
    let current = current?;
    let top = ui.cursor().top();
    // "Now playing from <where the songs come from>" on one line above the
    // song (28 Dec 2026), "Now playing" and the name bold, the words
    // between them quiet. A radio has no page, so its name is plain text.
    let narrow = covers_only(ui);
    if !narrow {
        let now = gettext(app.locale, "Now playing");
        match app.playing_from() {
            Some(from) => {
                let template = gettext(app.locale, "Now playing from {name}");
                let (before, after) = template.split_once("{name}").unwrap_or((&template, ""));
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 0.0;
                    let words = |ui: &mut egui::Ui, text: &str| {
                        for (piece, bold) in bold_pieces(text, &now) {
                            let (font, color) = if bold {
                                (theme::semibold(14.0), palette.text)
                            } else {
                                (theme::regular(14.0), palette.secondary)
                            };
                            theme::text(ui, piece, font, color);
                        }
                    };
                    words(ui, before);
                    // A long name is cut short, leaving room for the words
                    // after it (phones are about 360 points wide).
                    let after_width: f32 = bold_pieces(after, &now)
                        .into_iter()
                        .map(|(piece, bold)| {
                            let font = if bold {
                                theme::semibold(14.0)
                            } else {
                                theme::regular(14.0)
                            };
                            ui.painter()
                                .layout_no_wrap(piece.to_string(), font, palette.text)
                                .size()
                                .x
                        })
                        .sum();
                    ui.scope(|ui| {
                        ui.set_max_width((ui.available_width() - after_width).max(0.0));
                        match from.page {
                            Some(page) => {
                                if theme::link(ui, from.name, theme::semibold(14.0), palette.text)
                                    .clicked()
                                {
                                    app.actions.push(Action::Open(page));
                                }
                            }
                            None => {
                                theme::text(ui, from.name, theme::semibold(14.0), palette.text);
                            }
                        }
                    });
                    words(ui, after);
                });
            }
            None => {
                theme::text(ui, now, theme::semibold(14.0), palette.text);
            }
        }
        ui.add_space(4.0);
    }
    let context = RowContext::Uris(Arc::from([current.uri().to_string()]));
    widgets::track_row(
        ui,
        app,
        TrackRow {
            index: 0,
            number: Some(1),
            item: &current,
            context: &context,
            show_cover: true,
            show_album: !compact,
            added_at: None,
            added_by: None,
            show_added_by: false,
            show_plays: false,
            compact,
            thin: false,
            shift: 0.0,
            picked: false,
            picked_songs: &[],
            pickable: false,
            picked_positions: &[],
            position: None,
            sync: None,
            repeats: &[],
        },
    );
    Some(Rect::from_x_y_ranges(
        ui.max_rect().x_range(),
        top..=ui.cursor().top(),
    ))
}

/// `text` cut where it holds `bold` (a translation's "Now playing"), each
/// piece with whether it is bold; empty pieces left out.
fn bold_pieces<'a>(text: &'a str, bold: &str) -> Vec<(&'a str, bool)> {
    let found = (!bold.is_empty()).then(|| text.find(bold)).flatten();
    let pieces = match found {
        Some(at) => vec![
            (&text[..at], false),
            (&text[at..at + bold.len()], true),
            (&text[at + bold.len()..], false),
        ],
        None => vec![(text, false)],
    };
    pieces.into_iter().filter(|(piece, _)| !piece.is_empty()).collect()
}

fn row_height(compact: bool) -> f32 {
    if compact {
        theme::COMPACT_ROW_HEIGHT
    } else {
        theme::ROW_HEIGHT
    }
}

/// The user's own songs, which take drops and moves. `upward` lists them
/// last first, so the next to play sits at the bottom, by the playing song.
fn playing_next(app: &mut App, ui: &mut egui::Ui, compact: bool, upward: bool) {
    let palette = app.palette;
    let reorderable = app.queue_locally_reorderable();
    let narrow = covers_only(ui);
    let row_height = row_height(compact);
    let queue_len = app.queue.get().map(|queue| queue.queue.len()).unwrap_or(0);
    // The user's own songs get their own section next to the playing one;
    // the playing context's rows lie beyond under the usual heading. One
    // numbering runs through both, because that is the order things play.
    let queued_len = app.queued_rows_len().min(queue_len);
    if queued_len == 0 {
        return;
    }
    // The trash sits with the songs it removes: only this section is the
    // user's to clear, the context beyond plays itself.
    if narrow {
        heading_rule(ui, &palette);
    } else {
        ui.horizontal(|ui| {
            theme::text(
                ui,
                gettext(
                    app.locale,
                    // Translators: Songs added manually, before the current playlist or album continues.
                    "Playing next",
                ),
                theme::semibold(14.0),
                palette.text,
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                clear_button(app, ui);
            });
        });
        ui.add_space(4.0);
    }
    if reorderable && egui::DragAndDrop::has_payload_of_type::<DragTrack>(ui.ctx()) {
        widgets::scroll_during_drag(ui);
    }
    let gap = ui.spacing().item_spacing.y;
    // Calculate the nearest drop slot from fixed row height because
    // virtualized rows are not all available during drawing.
    let list_top = ui.cursor().top();
    // Bound the hit test to Playing next's own rows and the space beyond
    // their last to play, where the append-at-the-end slot sits: below
    // them, or above them read upward. The scroll area's clip rect also
    // covers Next up, which is never a drop target.
    let rows_bottom = list_top + queued_len as f32 * (row_height + gap);
    let section_rect = egui::Rect::from_min_max(
        egui::pos2(
            ui.clip_rect().left(),
            if upward { list_top - SECTION_GAP } else { list_top },
        ),
        egui::pos2(
            ui.clip_rect().right(),
            if upward { rows_bottom } else { rows_bottom + SECTION_GAP },
        ),
    );
    // The slot as drawn, counted from the top: read upward, the slot above
    // the top row is the end of the queue.
    let drawn_slot = reorderable
        .then(|| {
            egui::DragAndDrop::payload::<DragTrack>(ui.ctx())?;
            if !ui.rect_contains_pointer(section_rect) {
                return None;
            }
            let pos = ui
                .ctx()
                .pointer_latest_pos()
                .filter(|pos| section_rect.contains(*pos))?;
            let row = ((pos.y - list_top) / (row_height + gap)).max(0.0);
            Some((row.round() as usize).min(queued_len))
        })
        .flatten();
    widgets::virtual_rows(ui, queued_len, row_height + gap, |ui, drawn| {
        let width = ui.available_width();
        let shift = ui.ctx().animate_value_with_time(
            ui.id().with(("queue-move-shift", drawn)),
            match drawn_slot {
                Some(slot) if drawn < slot => -4.0,
                Some(_) => 4.0,
                None => 0.0,
            },
            crate::motion::seconds(ui.ctx(), 0.12),
        );
        let index = if upward { queued_len - 1 - drawn } else { drawn };
        queue_row(app, ui, index, compact, shift);
        ui.allocate_space(egui::vec2(width, gap));
    });
    if let Some(drawn) = drawn_slot {
        let y = list_top + drawn as f32 * (row_height + gap);
        ui.painter().hline(
            ui.max_rect().x_range().shrink(8.0),
            y,
            egui::Stroke::new(2.0, palette.accent),
        );
        let slot = if upward { queued_len - drawn } else { drawn };
        if ui.input(|input| input.pointer.button_released(egui::PointerButton::Primary))
            && let Some(track) = egui::DragAndDrop::take_payload::<DragTrack>(ui.ctx())
        {
            match track.from.as_ref() {
                Some((origin, from)) if origin == "queue" => {
                    let from = *from as usize;
                    let uri = track.items[0].uri();
                    // Playback can advance mid-drag and shift queue
                    // indices; trust the recorded one only if it still
                    // names the dragged song, otherwise find where that
                    // song actually sits now. Not there at all means it
                    // left the queue, so there is nothing left to move.
                    let from = if app.manual_queue.get(from).map(String::as_str) == Some(uri) {
                        Some(from)
                    } else {
                        app.manual_queue.iter().position(|queued| queued == uri)
                    };
                    // A row dropped back on its own edges moves nothing.
                    if let Some(from) = from
                        && slot != from
                        && slot != from + 1
                    {
                        app.actions.push(Action::MoveInQueue { from, to: slot });
                    }
                }
                _ => {
                    app.actions.push(Action::InsertInQueue {
                        items: track.items.clone(),
                        position: slot,
                    });
                }
            }
        }
    }
    ui.add_space(SECTION_GAP);
}

/// What the playing context plays after the user's own songs. With Playing
/// next empty, the panel holds no drop target at all: every row here plays
/// from the context and is never rewritten. The player bar's Queue button
/// still takes the drop. `upward` lists it furthest first.
fn next_up(app: &mut App, ui: &mut egui::Ui, compact: bool, upward: bool) {
    let palette = app.palette;
    let queue_len = app.queue.get().map(|queue| queue.queue.len()).unwrap_or(0);
    let queued_len = app.queued_rows_len().min(queue_len);
    if queue_len <= queued_len {
        return;
    }
    if covers_only(ui) {
        heading_rule(ui, &palette);
    } else {
        theme::text(
            ui,
            gettext(
                app.locale,
                // Translators: Upcoming songs from the current playlist or album, after manually queued songs.
                "Next up",
            ),
            theme::semibold(14.0),
            palette.text,
        );
        ui.add_space(4.0);
    }
    let count = queue_len - queued_len;
    widgets::virtual_rows(ui, count, row_height(compact), |ui, drawn| {
        let index = if upward { count - 1 - drawn } else { drawn };
        queue_row(app, ui, queued_len + index, compact, 0.0);
    });
    if upward {
        ui.add_space(SECTION_GAP);
    }
}

fn queue_is_empty(app: &App) -> bool {
    app.queue.get().is_none_or(|queue| queue.queue.is_empty())
}

/// What played, newest first, or read `upward` oldest first, so the
/// newest sits at the bottom by the playing song, and more loads above.
fn recents_contents(app: &mut App, ui: &mut egui::Ui, upward: bool) {
    let palette = app.palette;
    // Share the rows to avoid borrow issues while drawing. The rows are both
    // histories as one: what was played here, which Spotify is never told
    // about, and what Spotify knows of every other device.
    let items = Arc::clone(&app.recents_view);
    let repeats = Arc::clone(&app.recents_repeats);
    let loading = app.recents.loading;
    let error = app.recents.error.clone();
    let loaded_once = app.recents.loaded_once;

    if items.is_empty() {
        if loading {
            widgets::loading_row(ui, &palette, app.locale);
            return;
        }
        if let Some(err) = error {
            ui.horizontal(|ui| {
                ui.add_space(8.0);
                theme::icon(ui, Icon::CircleAlert, 16.0, palette.danger);
                theme::text(ui, &err, theme::regular(13.0), palette.secondary);
                if theme::soft_button(
                    ui,
                    &palette,
                    Some(Icon::Refresh),
                    &gettext(app.locale, "Retry"),
                    false,
                )
                .clicked()
                {
                    app.actions.push(Action::ReloadRecents);
                }
            });
            return;
        }
        if loaded_once {
            widgets::empty_state(
                ui,
                &palette,
                Icon::Clock,
                &gettext(app.locale, "No recent plays"),
                &gettext(app.locale, "Played songs appear here."),
            );
        } else {
            widgets::loading_row(ui, &palette, app.locale);
        }
        return;
    }

    // Show error inline if we have items but also an error on next page.
    if let Some(err) = error {
        ui.horizontal(|ui| {
            theme::icon(ui, Icon::CircleAlert, 14.0, palette.danger);
            theme::text(ui, &err, theme::regular(12.0), palette.secondary);
            if theme::soft_button(
                ui,
                &palette,
                Some(Icon::Refresh),
                &gettext(app.locale, "Retry"),
                false,
            )
            .clicked()
            {
                app.actions.push(Action::LoadMoreRecents);
            }
        });
        ui.add_space(6.0);
    }

    if upward {
        more_recents(app, ui, true);
    }
    let row_height = theme::COMPACT_ROW_HEIGHT;
    let count = items.len();
    // Build PlayableItems on the fly; virtual_rows needs stable index.
    widgets::virtual_rows(ui, count, row_height, |ui, drawn| {
        let index = if upward { count - 1 - drawn } else { drawn };
        let entry = &items[index];
        // Need owned PlayableItem for track_row; clone track.
        let item = PlayableItem::Track(entry.track.clone());
        let context = RowContext::Uris(Arc::from([entry.track.uri.clone()]));
        widgets::track_row(
            ui,
            app,
            TrackRow {
                index,
                number: None,
                item: &item,
                context: &context,
                show_cover: true,
                show_album: false,
                added_at: entry.played_at.as_deref(),
                added_by: None,
                show_added_by: false,
                show_plays: false,
                compact: true,
                thin: false,
                shift: 0.0,
                picked: false,
                picked_songs: &[],
                pickable: false,
                picked_positions: &[],
                position: None,
                sync: None,
                repeats: repeats.get(index).map_or(&[], Vec::as_slice),
            },
        );
    });

    if !upward {
        more_recents(app, ui, false);
    }
}

/// Past the oldest play: loading more, or a button that loads more, which
/// also loads by itself once scrolled near. Read `upward`, it sits above.
fn more_recents(app: &mut App, ui: &mut egui::Ui, upward: bool) {
    let palette = app.palette;
    if app.recents.loading {
        ui.add_space(8.0);
        widgets::loading_row(ui, &palette, app.locale);
        if upward {
            ui.add_space(8.0);
        }
    } else if !app.recents.complete {
        ui.add_space(8.0);
        // Auto-load when near end, plus manual button as fallback.
        let can_load = app.recents.can_load_more();
        // Check if scroll is near end (same heuristic as widgets::load_more_when_near_end)
        let clip = ui.clip_rect();
        let cursor = ui.cursor().top();
        let near = if upward {
            clip.top() - cursor < 900.0
        } else {
            cursor - clip.bottom() < 900.0
        };
        if can_load && near {
            app.actions.push(Action::LoadMoreRecents);
        }
        if theme::soft_button(
            ui,
            &palette,
            Some(Icon::Refresh),
            &gettext(app.locale, "Load more"),
            false,
        )
        .clicked()
        {
            app.actions.push(Action::LoadMoreRecents);
        }
    }
}

/// One row of the queue, numbered and indexed by its place in the whole
/// queue, whichever section it sits in. `shift` parts rows around the slot
/// a dragged row would land in, in the "Playing next" section only.
fn queue_row(app: &mut App, ui: &mut egui::Ui, index: usize, compact: bool, shift: f32) {
    let Some(item) = app
        .queue
        .get()
        .and_then(|queue| queue.queue.get(index))
        .cloned()
    else {
        return;
    };
    widgets::track_row(
        ui,
        app,
        TrackRow {
            index,
            number: Some(index + 1),
            item: &item,
            context: &RowContext::Queue,
            show_cover: true,
            show_album: !compact,
            added_at: None,
            added_by: None,
            show_added_by: false,
            show_plays: false,
            compact,
            thin: false,
            shift,
            picked: false,
            picked_songs: &[],
            pickable: false,
            picked_positions: &[],
            position: None,
            sync: None,
            repeats: &[],
        },
    );
}

#[cfg(test)]
mod tests {
    use super::bold_pieces;

    #[test]
    fn now_playing_is_bold_wherever_a_language_puts_it() {
        assert_eq!(
            bold_pieces("Now playing from ", "Now playing"),
            vec![("Now playing", true), (" from ", false)]
        );
        // Japanese puts the name first: "{name}から再生中".
        assert_eq!(
            bold_pieces("\u{304b}\u{3089}\u{518d}\u{751f}\u{4e2d}", "\u{518d}\u{751f}\u{4e2d}"),
            vec![("\u{304b}\u{3089}", false), ("\u{518d}\u{751f}\u{4e2d}", true)]
        );
        // A translation that words it differently is drawn plain.
        assert_eq!(bold_pieces("Spielt aus ", "Jetzt"), vec![("Spielt aus ", false)]);
        assert_eq!(bold_pieces("", "Now playing"), Vec::<(&str, bool)>::new());
    }
}
