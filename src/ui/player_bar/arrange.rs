//! A computer's player bar as arranged (round 179): which of its parts
//! show and in what order, laid out the way the bar always was while left
//! as it came, and arrange mode, where the parts are dragged along the bar
//! itself while its buttons rest.

use std::borrow::Cow;

use egui::{Rect, Sense, Stroke, pos2, vec2};

use crate::app::App;
use crate::i18n::{Locale, gettext, pgettext};
use crate::model::Action;
use crate::settings::{BarItem, BarSlot, Settings, bar_default, bar_normalized};
use crate::theme;

use super::{
    COVER_AND_HEART, GAP, MAIN_TILE, MUTE_ROOM, PART_GAP, PROGRESS_LEAST, PROGRESS_PAD, SONG_WIDTHS,
    SongLook, SongPiece, VOLUME_BOX_ROOM, VOLUME_ROOM, seek_inset, song_slots, stack_size,
    transport_width,
};

/// What a part is laid out with: the song's pieces side by side go
/// together, as do the volume's; the play buttons and the seek bar stand
/// alone.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum RunKind {
    Transport,
    Song,
    Seek,
    Volume,
}

impl RunKind {
    fn of(item: BarItem) -> Self {
        match item {
            BarItem::Transport => Self::Transport,
            BarItem::Heart | BarItem::Add | BarItem::Cover | BarItem::Words => Self::Song,
            BarItem::Seek => Self::Seek,
            BarItem::Volume | BarItem::Mute | BarItem::Percent => Self::Volume,
        }
    }
}

/// The song's piece a part is, if it is one.
fn song_piece(item: BarItem) -> Option<SongPiece> {
    match item {
        BarItem::Heart => Some(SongPiece::Heart),
        BarItem::Add => Some(SongPiece::Add),
        BarItem::Cover => Some(SongPiece::Cover),
        BarItem::Words => Some(SongPiece::Words),
        _ => None,
    }
}

fn bar_item(piece: SongPiece) -> BarItem {
    match piece {
        SongPiece::Heart => BarItem::Heart,
        SongPiece::Add => BarItem::Add,
        SongPiece::Cover => BarItem::Cover,
        SongPiece::Words => BarItem::Words,
    }
}

fn pieces(items: &[BarItem]) -> Vec<SongPiece> {
    items.iter().filter_map(|item| song_piece(*item)).collect()
}

/// A volume part's room.
fn volume_room(item: BarItem) -> f32 {
    match item {
        BarItem::Volume => VOLUME_ROOM,
        BarItem::Mute => MUTE_ROOM,
        BarItem::Percent => VOLUME_BOX_ROOM,
        _ => 0.0,
    }
}

/// A volume run's room: its parts' rooms, but for the gap past the last
/// (round 181: the parts stand a gap apart, the runs a group apart).
fn volume_across(items: &[BarItem]) -> f32 {
    let rooms: f32 = items.iter().map(|item| volume_room(*item)).sum();
    if items.iter().any(|item| volume_room(*item) > 0.0) {
        rooms - GAP
    } else {
        0.0
    }
}

/// The least room the song's words are given when squeezed.
const WORDS_LEAST: f32 = 40.0;

/// The whole song's room in a computer's bar `width` across and `height`
/// tall, with every piece, as before round 179, and its pieces' least.
fn song_room(width: f32, height: f32) -> (f32, f32) {
    let least = SongLook::bar(height, false).least();
    let room =
        (width * 0.2).clamp(SONG_WIDTHS.0, SONG_WIDTHS.1) + (least - COVER_AND_HEART).max(0.0);
    (room, least)
}

/// The order the others' room comes off the bar's width in, the play
/// buttons', the song's then the volume's, as before round 179, so the
/// default's seek bar is the same to the last bit.
fn subtract_rank(kind: RunKind) -> u8 {
    match kind {
        RunKind::Transport => 0,
        RunKind::Song => 1,
        RunKind::Volume => 2,
        RunKind::Seek => 3,
    }
}

/// Parts laid out together, in a column of the bar.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Run {
    pub(super) kind: RunKind,
    /// Left to right.
    pub(super) items: Vec<BarItem>,
    /// Its column, the bar's height.
    pub(super) rect: Rect,
    /// Dropped where it is, out of the row.
    pub(super) free: bool,
}

/// Where a computer's bar puts its parts as arranged: the row's parts from
/// either end, those before the seek bar's place from the left and those
/// after it from the right, the seek bar between them, then any dropped
/// where they are. Left as it came, this is the bar before round 179.
#[derive(Clone, Debug)]
pub(super) struct Arranged {
    /// The row's left to right, then the free ones.
    pub(super) runs: Vec<Run>,
    /// The song's words don't fit beside its cover, so they go over the
    /// seek bar.
    pub(super) compact: bool,
    height: f32,
}

impl Arranged {
    /// `slots` arranged in `rect`, the bar's inside, made whole already;
    /// `volume_box` says whether the percent box shows. Narrow, the row's
    /// volume triangle gives way first, then the words, which go over the
    /// seek bar; a part that doesn't show takes no room.
    pub(super) fn of(rect: Rect, slots: &[BarSlot], volume_box: bool) -> Self {
        let width = rect.width();
        let height = rect.height();
        let (song_room, song_least) = song_room(width, height);
        let shows = |slot: &BarSlot| {
            if slot.item == BarItem::Percent {
                volume_box
            } else {
                slot.shown
            }
        };
        let middle_at = slots
            .iter()
            .position(|slot| slot.item == BarItem::Seek)
            .unwrap_or(slots.len());
        // The row, each part with whether it stands before the seek bar's
        // place, which stays where it is even while the seek bar is hidden.
        let row: Vec<(BarItem, bool)> = slots
            .iter()
            .enumerate()
            .filter(|(_, slot)| shows(slot) && slot.free.is_none())
            .map(|(index, slot)| (slot.item, index < middle_at))
            .collect();
        let in_row = |item: BarItem| row.iter().any(|(each, _)| *each == item);
        let seek = in_row(BarItem::Seek);
        let words_shown = in_row(BarItem::Words);
        let runs_of = |volume: bool| {
            let mut runs: Vec<(RunKind, Vec<BarItem>, bool)> = Vec::new();
            for &(item, before) in &row {
                if item == BarItem::Volume && !volume {
                    continue;
                }
                let kind = RunKind::of(item);
                match runs.last_mut() {
                    Some((last, items, side))
                        if *last == kind
                            && *side == before
                            && matches!(kind, RunKind::Song | RunKind::Volume) =>
                    {
                        items.push(item);
                    }
                    _ => runs.push((kind, vec![item], before)),
                }
            }
            runs
        };
        // `squeeze` is taken off the words' room, without the seek bar in
        // the row to give way, but never past their least.
        let across = |kind: RunKind, items: &[BarItem], compact: bool, squeeze: f32| match kind {
            RunKind::Transport => transport_width(),
            RunKind::Seek => 0.0,
            RunKind::Volume => volume_across(items),
            RunKind::Song => {
                let look = SongLook::bar(height, compact).with_pieces(&pieces(items));
                if items.contains(&BarItem::Words) && !compact {
                    // Less what the pieces it lacks would take: nothing,
                    // exactly, with all of them.
                    let whole = look.least() - song_least + song_room;
                    if squeeze > 0.0 {
                        (whole - squeeze).max(look.least() + WORDS_LEAST).min(whole)
                    } else {
                        whole
                    }
                } else {
                    look.least()
                }
            }
        };
        // What is left for the seek bar between the two ends.
        let middle = |runs: &[(RunKind, Vec<BarItem>, bool)], compact: bool, squeeze: f32| {
            let mut others = runs
                .iter()
                .filter(|(kind, ..)| *kind != RunKind::Seek)
                .collect::<Vec<_>>();
            others.sort_by_key(|(kind, ..)| subtract_rank(*kind));
            // A gap beside each, the seek bar between; without it in the
            // row, one fewer, the room left over between the two ends.
            let gaps = PART_GAP * (others.len() as f32 - if seek { 0.0 } else { 1.0 }).max(0.0);
            others.into_iter().fold(width, |left, (kind, items, _)| {
                left - across(*kind, items, compact, squeeze)
            }) - gaps
        };
        let need = if seek { PROGRESS_LEAST } else { 0.0 };
        let mut volume = true;
        let mut compact = false;
        let mut squeeze = 0.0;
        if middle(&runs_of(volume), compact, squeeze) < need {
            volume = false;
        }
        // Without the seek bar in the row, the words give up room first,
        // to their least, before they go out of the row.
        if !seek && words_shown {
            squeeze = (-middle(&runs_of(volume), compact, squeeze)).max(0.0);
        }
        if words_shown && middle(&runs_of(volume), compact, squeeze) < need {
            compact = true;
        }
        let row_runs = runs_of(volume);
        let seek_across = middle(&row_runs, compact, squeeze).max(0.0);
        let column = |left: f32, across: f32| {
            Rect::from_min_max(pos2(left, rect.top()), pos2(left + across, rect.bottom()))
        };
        let mut runs = Vec::new();
        let mut x = rect.left();
        for (kind, items, _) in row_runs
            .iter()
            .filter(|(kind, _, before)| *before && *kind != RunKind::Seek)
        {
            let wide = across(*kind, items, compact, squeeze);
            let place = column(x, wide);
            runs.push(Run {
                kind: *kind,
                items: items.clone(),
                rect: place,
                free: false,
            });
            x = place.right() + PART_GAP;
        }
        if seek {
            runs.push(Run {
                kind: RunKind::Seek,
                items: vec![BarItem::Seek],
                rect: column(x, seek_across),
                free: false,
            });
        }
        let mut right = Vec::new();
        let mut x = rect.right();
        for (kind, items, _) in row_runs
            .iter()
            .filter(|(kind, _, before)| !*before && *kind != RunKind::Seek)
            .rev()
        {
            let wide = across(*kind, items, compact, squeeze);
            x -= wide;
            right.push(Run {
                kind: *kind,
                items: items.clone(),
                rect: column(x, wide),
                free: false,
            });
            x -= PART_GAP;
        }
        runs.extend(right.into_iter().rev());
        // Those dropped where they are keep their own room, kept inside
        // the bar, the seek bar its least.
        for slot in slots.iter().filter(|slot| shows(slot)) {
            let Some(share) = slot.free else {
                continue;
            };
            let kind = RunKind::of(slot.item);
            let wide = match kind {
                RunKind::Seek => PROGRESS_LEAST.min(width),
                _ => across(kind, &[slot.item], false, 0.0),
            };
            let centre = rect.left() + share * width;
            let left = (centre - wide / 2.0)
                .min(rect.right() - wide)
                .max(rect.left());
            runs.push(Run {
                kind,
                items: vec![slot.item],
                rect: column(left, wide),
                free: true,
            });
        }
        Self {
            runs,
            compact,
            height,
        }
    }

    /// Whether `run`'s words go over the seek bar: a free part never does.
    pub(super) fn compact_for(&self, run: &Run) -> bool {
        self.compact && !run.free
    }

    /// How a song run is laid out.
    pub(super) fn look(&self, run: &Run) -> SongLook {
        SongLook::bar(self.height, self.compact_for(run)).with_pieces(&pieces(&run.items))
    }

    /// The seek bar's room in a seek run, a sixth of the bar clear above
    /// and below, and its grab, all but the least room above and below.
    pub(super) fn seek_rooms(&self, run: &Run) -> (Rect, Rect) {
        (
            run.rect.shrink2(vec2(0.0, seek_inset(self.height))),
            run.rect.shrink2(vec2(0.0, PROGRESS_PAD)),
        )
    }

    /// Whether `item` is drawn at all.
    pub(super) fn has(&self, item: BarItem) -> bool {
        self.runs.iter().any(|run| run.items.contains(&item))
    }

    /// Each part drawn, with where it stands and whether it is free: the
    /// row's left to right, then the free ones.
    pub(super) fn outlines(&self) -> Vec<(BarItem, Rect, bool)> {
        let mut outlines = Vec::new();
        for run in &self.runs {
            let middle = run.rect.center().y;
            match run.kind {
                RunKind::Transport => outlines.push((
                    BarItem::Transport,
                    Rect::from_center_size(run.rect.center(), vec2(run.rect.width(), MAIN_TILE)),
                    run.free,
                )),
                RunKind::Seek => outlines.push((BarItem::Seek, self.seek_rooms(run).0, run.free)),
                RunKind::Song => {
                    for (piece, rect) in song_slots(run.rect, self.look(run), f32::INFINITY) {
                        outlines.push((bar_item(piece), rect, run.free));
                    }
                }
                RunKind::Volume => {
                    let mut x = run.rect.left();
                    for &item in &run.items {
                        let wide = volume_room(item);
                        // The mute tile's outline holds the moon under it
                        // too: they move as one (round 183).
                        let tall = if item == BarItem::Mute {
                            stack_size(self.height).1.max(MAIN_TILE)
                        } else {
                            MAIN_TILE
                        };
                        outlines.push((
                            item,
                            Rect::from_min_max(
                                pos2(x, middle - tall / 2.0),
                                pos2(x + (wide - GAP).max(0.0), middle + tall / 2.0),
                            ),
                            run.free,
                        ));
                        x += wide;
                    }
                }
            }
        }
        outlines
    }
}

/// Where a part dropped with its middle at `x` lands in the row, `row` the
/// row's parts left to right without it: the nearest of the places before
/// the first, between two side by side and after the last. Gives where
/// that place is across and the part it goes before, None at the end.
pub(super) fn snap_place(row: &[(BarItem, Rect)], x: f32) -> (f32, Option<BarItem>) {
    let (Some(first), Some(last)) = (row.first(), row.last()) else {
        return (x, None);
    };
    let mut places = Vec::with_capacity(row.len() + 1);
    places.push((first.1.left(), Some(first.0)));
    for pair in row.windows(2) {
        places.push((
            (pair[0].1.right() + pair[1].1.left()) / 2.0,
            Some(pair[1].0),
        ));
    }
    places.push((last.1.right(), None));
    places
        .into_iter()
        .min_by(|a, b| (a.0 - x).abs().total_cmp(&(b.0 - x).abs()))
        .unwrap_or((x, None))
}

/// `slots` with `item` taken back into the row before `before`, or at the
/// end.
pub(super) fn moved(slots: &[BarSlot], item: BarItem, before: Option<BarItem>) -> Vec<BarSlot> {
    let mut slots = slots.to_vec();
    let Some(from) = slots.iter().position(|slot| slot.item == item) else {
        return slots;
    };
    let mut slot = slots.remove(from);
    slot.free = None;
    let at = before
        .and_then(|before| slots.iter().position(|slot| slot.item == before))
        .unwrap_or(slots.len());
    slots.insert(at, slot);
    slots
}

/// `slots` with `item` dropped where it is, its middle `share` of the way
/// across the bar.
pub(super) fn freed(slots: &[BarSlot], item: BarItem, share: f32) -> Vec<BarSlot> {
    let mut slots = slots.to_vec();
    for slot in slots.iter_mut().filter(|slot| slot.item == item) {
        slot.free = Some(share.clamp(0.0, 1.0));
    }
    slots
}

/// Where a part `across` wide, dropped with its middle at `centre`, stands
/// in `bar`, as a share of its width: kept wholly inside it.
pub(super) fn free_share(bar: Rect, across: f32, centre: f32) -> f32 {
    let half = (across / 2.0).min(bar.width() / 2.0);
    let centre = centre.clamp(bar.left() + half, bar.right() - half);
    ((centre - bar.left()) / bar.width().max(1.0)).clamp(0.0, 1.0)
}

/// The bar as arranged in `settings`, made whole: the default for the play
/// buttons' end until it is arranged. A phone has no Play bar section to
/// put a part back with, so there an arrangement carried over from a
/// computer is left aside and the bar is the default.
pub(crate) fn slots(settings: &Settings) -> Vec<BarSlot> {
    match &settings.player_bar_layout {
        Some(saved) if !cfg!(target_os = "android") => {
            bar_normalized(saved, settings.transport_side)
        }
        _ => bar_default(settings.transport_side),
    }
}

/// Keeps `slots` as the bar's arrangement: as None while it is the default.
fn store(settings: &mut Settings, slots: Vec<BarSlot>) {
    settings.player_bar_layout = (slots != bar_default(settings.transport_side)).then_some(slots);
}

/// Whether `item` shows: the percent box as **Volume percent box** says.
pub(crate) fn shown(settings: &Settings, item: BarItem) -> bool {
    if item == BarItem::Percent {
        return settings.volume_box;
    }
    slots(settings)
        .iter()
        .find(|slot| slot.item == item)
        .is_none_or(|slot| slot.shown)
}

/// Shows or hides `item`.
pub(crate) fn set_shown(settings: &mut Settings, item: BarItem, on: bool) {
    if item == BarItem::Percent {
        settings.volume_box = on;
        return;
    }
    let mut slots = slots(settings);
    for slot in slots.iter_mut().filter(|slot| slot.item == item) {
        slot.shown = on;
    }
    store(settings, slots);
}

/// Every part shown, in its place for the play buttons' end.
pub(crate) fn reset(settings: &mut Settings) {
    settings.player_bar_layout = None;
    settings.volume_box = true;
}

/// A part's name, in the checklists and for screen readers.
pub(crate) fn part_name(locale: Locale, item: BarItem) -> Cow<'static, str> {
    match item {
        // Translators: A part of the player bar, in its checklist: the shuffle, previous, play, next and repeat buttons, as one block.
        BarItem::Transport => pgettext(locale, "player bar part", "Play buttons"),
        // Translators: A part of the player bar, in its checklist: the heart that saves the song to Liked Songs.
        BarItem::Heart => pgettext(locale, "player bar part", "Heart"),
        // Translators: A part of the player bar, in its checklist: the plus button that adds the song to playlists.
        BarItem::Add => pgettext(locale, "player bar part", "Add button"),
        // Translators: A part of the player bar, in its checklist: the playing song's album cover.
        BarItem::Cover => pgettext(locale, "player bar part", "Cover"),
        // Translators: A part of the player bar, in its checklist: the playing song's title and its artists.
        BarItem::Words => pgettext(locale, "player bar part", "Title and artists"),
        // Translators: A part of the player bar, in its checklist: the bar showing how far the song has played, with its times.
        BarItem::Seek => pgettext(locale, "player bar part", "Seek bar"),
        // Translators: A part of the player bar, in its checklist: the triangle that sets the volume.
        BarItem::Volume => pgettext(locale, "player bar part", "Volume triangle"),
        // Translators: A part of the player bar, in its checklist: the speaker button that mutes the sound.
        BarItem::Mute => pgettext(locale, "player bar part", "Mute button"),
        // Translators: A part of the player bar, in its checklist: the small box showing the volume's percent.
        BarItem::Percent => pgettext(locale, "player bar part", "Percent box"),
    }
}

/// The parts' checklist, wrapped to the room there is: a tick and the name
/// of each. Returns whether any changed.
pub(crate) fn parts_checklist(app: &mut App, ui: &mut egui::Ui) -> bool {
    let palette = app.palette;
    let mut changed = false;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(14.0, 8.0);
        for item in BarItem::ALL {
            let name = part_name(app.locale, item);
            let on = shown(&app.settings, item);
            let pressed = ui
                .horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    let tick = super::super::colours::tick_box(ui, &palette, on, &name);
                    let label = ui.add(
                        egui::Label::new(
                            egui::RichText::new(name.as_ref())
                                .font(theme::regular(13.0))
                                .color(palette.text),
                        )
                        .selectable(false)
                        .sense(Sense::click()),
                    );
                    tick.clicked() || label.clicked()
                })
                .inner;
            if pressed {
                set_shown(&mut app.settings, item, !on);
                changed = true;
            }
        }
    });
    changed
}

/// The song's optional lines beside the cover, ticked on or off: where it
/// plays from and its album (round 181). Returns whether either changed.
pub(crate) fn song_lines_checklist(app: &mut App, ui: &mut egui::Ui) -> bool {
    let palette = app.palette;
    let locale = app.locale;
    let mut changed = false;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(14.0, 8.0);
        let lines = [
            // Translators: In Settings, Lines beside the cover: where the playing song plays from, such as a playlist or an album, over its title in the player bar.
            (gettext(locale, "Playing from"), &mut app.settings.player_bar_from),
            (gettext(locale, "Album"), &mut app.settings.player_bar_album),
        ];
        for (name, on) in lines {
            let pressed = ui
                .horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    let tick = super::super::colours::tick_box(ui, &palette, *on, &name);
                    let label = ui.add(
                        egui::Label::new(
                            egui::RichText::new(name.as_ref())
                                .font(theme::regular(13.0))
                                .color(palette.text),
                        )
                        .selectable(false)
                        .sense(Sense::click()),
                    );
                    tick.clicked() || label.clicked()
                })
                .inner;
            if pressed {
                *on = !*on;
                changed = true;
            }
        }
    });
    changed
}

const ARRANGING_ID: &str = "player-bar-arranging";
/// Where a part being dragged was pressed, across, and where the pointer
/// was last seen on the way: a finger lifted gives no place of its own.
const DRAG_FROM_ID: &str = "player-bar-arrange-from";
/// How far an outline stands out from its part, and how round it is.
const OUTLINE_PAD: f32 = 3.0;
const OUTLINE_RADIUS: f32 = 6.0;

/// Whether the bar is being arranged.
pub(crate) fn arranging(ctx: &egui::Context) -> bool {
    ctx.data(|data| data.get_temp::<bool>(egui::Id::new(ARRANGING_ID)))
        .unwrap_or(false)
}

/// Starts or ends arrange mode.
pub(crate) fn set_arranging(ctx: &egui::Context, on: bool) {
    ctx.data_mut(|data| {
        data.insert_temp(egui::Id::new(ARRANGING_ID), on);
        data.remove::<(f32, f32)>(egui::Id::new(DRAG_FROM_ID));
    });
}

/// Over the bar while it is arranged, `bar` its inside: an outline round
/// each part, each dragged along the bar, into the nearest gap of the row
/// with Snap to places on, or left where it is dropped with it off. Done
/// in its panel ends it, as Escape does (see `keys::handle`).
pub(super) fn overlay(
    app: &mut App,
    ui: &mut egui::Ui,
    arranged: &Arranged,
    bar: Rect,
    slots: &[BarSlot],
) {
    let palette = app.palette;
    let snap = app.settings.player_bar_snap;
    let outlines = arranged.outlines();
    let (pointer, pressed_at) =
        ui.input(|input| (input.pointer.latest_pos(), input.pointer.press_origin()));
    let from_id = egui::Id::new(DRAG_FROM_ID);
    let row_without = |item: BarItem| {
        outlines
            .iter()
            .filter(|(each, _, free)| *each != item && !free)
            .map(|(each, rect, _)| (*each, *rect))
            .collect::<Vec<_>>()
    };
    let mut next = None;
    for &(item, rect, _) in &outlines {
        let area = rect.expand(OUTLINE_PAD);
        let name = part_name(app.locale, item);
        let response = ui
            .interact(
                area,
                egui::Id::new(("player-bar-arrange", item)),
                Sense::drag(),
            )
            .on_hover_cursor(egui::CursorIcon::Grab);
        response.widget_info(|| {
            egui::WidgetInfo::labeled(egui::WidgetType::Other, true, name.as_ref())
        });
        let lit = response.hovered() || response.dragged();
        ui.painter().rect_stroke(
            area,
            OUTLINE_RADIUS,
            Stroke::new(if lit { 2.0 } else { 1.0 }, palette.accent),
            egui::StrokeKind::Inside,
        );
        // From where it was pressed, not where the drag was first seen,
        // past egui's threshold.
        if response.drag_started()
            && let Some(from) = pressed_at.or(pointer)
        {
            ui.data_mut(|data| data.insert_temp(from_id, (from.x, from.x)));
        }
        let shift = if response.dragged() || response.drag_stopped() {
            let held = ui.data(|data| data.get_temp::<(f32, f32)>(from_id));
            match (held, pointer) {
                (Some((from, _)), Some(at)) => {
                    ui.data_mut(|data| data.insert_temp(from_id, (from, at.x)));
                    at.x - from
                }
                (Some((from, last)), None) => last - from,
                _ => 0.0,
            }
        } else {
            0.0
        };
        if response.dragged() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
            let ghost = area.translate(vec2(shift, 0.0));
            ui.painter()
                .rect_filled(ghost, OUTLINE_RADIUS, palette.accent.gamma_multiply(0.25));
            ui.painter().rect_stroke(
                ghost,
                OUTLINE_RADIUS,
                Stroke::new(2.0, palette.accent),
                egui::StrokeKind::Inside,
            );
            if snap {
                let (x, _) = snap_place(&row_without(item), ghost.center().x);
                ui.painter()
                    .vline(x, bar.y_range(), Stroke::new(3.0, palette.accent));
            }
        }
        if response.drag_stopped() {
            ui.data_mut(|data| data.remove::<(f32, f32)>(from_id));
            if shift.abs() >= 2.0 {
                let centre = rect.center().x + shift;
                next = Some(if snap {
                    let (_, before) = snap_place(&row_without(item), centre);
                    moved(slots, item, before)
                } else {
                    freed(slots, item, free_share(bar, rect.width(), centre))
                });
            }
        }
    }
    if let Some(next) = next {
        store(&mut app.settings, next);
        app.actions.push(Action::SettingsChanged);
    }
}

/// The small panel over the bar while it is arranged, `bar` its inside:
/// the checklist, Snap to places, Reset and Done.
pub(super) fn panel(app: &mut App, ctx: &egui::Context, bar: Rect) {
    let palette = app.palette;
    let locale = app.locale;
    egui::Area::new(egui::Id::new("player-bar-arrange-panel"))
        .order(egui::Order::Foreground)
        .fixed_pos(pos2(bar.center().x, bar.top() - 10.0))
        .pivot(egui::Align2::CENTER_BOTTOM)
        .show(ctx, |ui| {
            super::super::widgets::menu_frame(&palette).show(ui, |ui| {
                ui.set_max_width((bar.width() - 32.0).clamp(200.0, 620.0));
                theme::text(
                    ui,
                    // Translators: Over the player bar while it is arranged.
                    gettext(
                        locale,
                        "Drag the parts along the bar. Untick one to hide it.",
                    ),
                    theme::regular(13.0),
                    palette.secondary,
                );
                ui.add_space(8.0);
                let mut changed = parts_checklist(app, ui);
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    let snap = snap_label(locale);
                    if super::super::widgets::switch(
                        ui,
                        &palette,
                        &snap,
                        &mut app.settings.player_bar_snap,
                    )
                    .changed()
                    {
                        changed = true;
                    }
                    // Its name sets it too, as the checklist's names do.
                    let name = ui.add(
                        egui::Label::new(
                            egui::RichText::new(snap.as_ref())
                                .font(theme::regular(13.0))
                                .color(palette.text),
                        )
                        .selectable(false)
                        .sense(Sense::click()),
                    );
                    if name.clicked() {
                        app.settings.player_bar_snap = !app.settings.player_bar_snap;
                        changed = true;
                    }
                    ui.add_space(16.0);
                    if theme::soft_button(ui, &palette, None, &reset_label(locale), false).clicked()
                    {
                        reset(&mut app.settings);
                        changed = true;
                    }
                    if theme::pill_button(ui, &palette, &gettext(locale, "Done"), true).clicked() {
                        set_arranging(ctx, false);
                    }
                });
                if changed {
                    app.actions.push(Action::SettingsChanged);
                }
            });
        });
}

/// The setting that drops a dragged part into the nearest gap.
pub(crate) fn snap_label(locale: Locale) -> Cow<'static, str> {
    // Translators: A setting: a part dragged along the player bar lands in the nearest gap between the others.
    gettext(locale, "Snap to places")
}

/// The button that puts the bar back as it came.
pub(crate) fn reset_label(locale: Locale) -> Cow<'static, str> {
    // Translators: A button: every part of the player bar shown again, in its first place.
    gettext(locale, "Reset play bar")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::TransportSide;

    fn bar(width: f32) -> Rect {
        Rect::from_min_size(pos2(16.0, 700.0), vec2(width, 112.0))
    }

    /// An arrangement saved by round 179, the parts reordered and one
    /// dropped where it was, still reads and lays out in its order on
    /// round 181's scale: the row left to right as saved, the dropped part
    /// where it was, and a group's gap between the row's runs.
    #[test]
    fn a_bar_arranged_by_round_179_keeps_its_order() {
        let saved: crate::settings::Settings = serde_json::from_str(
            r#"{"player_bar_height": 153.25, "player_bar_snap": true, "volume_box": true,
                "player_bar_layout": [
                    {"item": "volume", "shown": true}, {"item": "mute", "shown": true},
                    {"item": "percent", "shown": true}, {"item": "seek", "shown": true},
                    {"item": "words", "shown": true}, {"item": "cover", "shown": true},
                    {"item": "heart", "shown": true}, {"item": "add", "shown": false},
                    {"item": "transport", "shown": true, "free": 0.75}]}"#,
        )
        .expect("round 179's settings read");
        let layout = saved.player_bar_layout.clone().expect("the arrangement kept");
        let slots = bar_normalized(&layout, saved.transport_side);
        let order = slots.iter().map(|slot| slot.item).collect::<Vec<_>>();
        assert_eq!(
            order,
            layout.iter().map(|slot| slot.item).collect::<Vec<_>>(),
            "nothing reordered"
        );
        let rect = Rect::from_min_size(pos2(16.0, 700.0), vec2(1888.0, 153.25));
        let arranged = Arranged::of(rect, &slots, saved.volume_box);
        let row = arranged
            .runs
            .iter()
            .filter(|run| !run.free)
            .collect::<Vec<_>>();
        let items = row
            .iter()
            .flat_map(|run| run.items.iter().copied())
            .collect::<Vec<_>>();
        assert_eq!(
            items,
            [
                BarItem::Volume,
                BarItem::Mute,
                BarItem::Percent,
                BarItem::Seek,
                BarItem::Words,
                BarItem::Cover,
                BarItem::Heart,
            ],
            "the row as saved, the hidden add button out"
        );
        for pair in row.windows(2) {
            assert!(pair[0].rect.right() <= pair[1].rect.left() + 1e-3, "{pair:?}");
        }
        let transport = run_of(&arranged, BarItem::Transport);
        assert!(transport.free, "the dropped play buttons stay where they were");
        assert!((transport.rect.center().x - (rect.left() + 0.75 * rect.width())).abs() < 1.0);
    }

    fn run_of(arranged: &Arranged, item: BarItem) -> &Run {
        arranged
            .runs
            .iter()
            .find(|run| run.items.contains(&item))
            .expect("drawn")
    }

    /// A drop lands in the nearest place: before the first part, between
    /// two, or after the last.
    #[test]
    fn a_dropped_part_snaps_to_the_nearest_gap() {
        let at = |left: f32, right: f32| Rect::from_min_max(pos2(left, 0.0), pos2(right, 10.0));
        let row = [
            (BarItem::Transport, at(0.0, 100.0)),
            (BarItem::Cover, at(120.0, 200.0)),
            (BarItem::Seek, at(220.0, 600.0)),
        ];
        assert_eq!(snap_place(&row, -40.0), (0.0, Some(BarItem::Transport)));
        assert_eq!(snap_place(&row, 30.0), (0.0, Some(BarItem::Transport)));
        assert_eq!(snap_place(&row, 90.0), (110.0, Some(BarItem::Cover)));
        assert_eq!(snap_place(&row, 250.0), (210.0, Some(BarItem::Seek)));
        assert_eq!(snap_place(&row, 590.0), (600.0, None));
        assert_eq!(snap_place(&[], 42.0), (42.0, None));
        // Moved before the seek bar, it joins the left end; at the end, the
        // right.
        let slots = bar_default(TransportSide::Left);
        let moved_slots = moved(&slots, BarItem::Mute, Some(BarItem::Seek));
        let seek = moved_slots
            .iter()
            .position(|slot| slot.item == BarItem::Seek);
        let mute = moved_slots
            .iter()
            .position(|slot| slot.item == BarItem::Mute);
        assert_eq!(mute.map(|at| at + 1), seek);
        let back = moved(&moved_slots, BarItem::Mute, Some(BarItem::Percent));
        assert_eq!(back, slots);
        let last = moved(&slots, BarItem::Transport, None);
        assert_eq!(last.last().map(|slot| slot.item), Some(BarItem::Transport));
        assert_eq!(moved_slots.len(), BarItem::ALL.len());
    }

    /// A part dropped where it is stays wholly inside the bar, however far
    /// out it was let go.
    #[test]
    fn a_free_part_stays_inside_the_bar() {
        let rect = bar(1248.0);
        assert_eq!(free_share(rect, 100.0, rect.left() - 500.0), 50.0 / 1248.0);
        assert_eq!(
            free_share(rect, 100.0, rect.right() + 500.0),
            1.0 - 50.0 / 1248.0
        );
        assert_eq!(free_share(rect, 100.0, rect.center().x), 0.5);
        assert_eq!(free_share(rect, 5000.0, rect.left()), 0.5);
        for share in [0.0, 1.0, 0.5, -3.0, 9.0] {
            let slots = freed(&bar_default(TransportSide::Left), BarItem::Transport, share);
            let arranged = Arranged::of(rect, &slots, true);
            let run = run_of(&arranged, BarItem::Transport);
            assert!(run.free);
            assert!(
                run.rect.left() >= rect.left() - 1e-3,
                "{share}: {:?}",
                run.rect
            );
            assert!(
                run.rect.right() <= rect.right() + 1e-3,
                "{share}: {:?}",
                run.rect
            );
        }
        let left = freed(&bar_default(TransportSide::Left), BarItem::Transport, 0.0);
        assert_eq!(
            run_of(&Arranged::of(rect, &left, true), BarItem::Transport)
                .rect
                .left(),
            rect.left()
        );
        let right = freed(&bar_default(TransportSide::Left), BarItem::Transport, 1.0);
        assert_eq!(
            run_of(&Arranged::of(rect, &right, true), BarItem::Transport)
                .rect
                .right(),
            rect.right()
        );
        // A free seek bar takes its least, or the bar on a narrow one.
        let seek = freed(&bar_default(TransportSide::Left), BarItem::Seek, 0.5);
        let narrow = Arranged::of(bar(200.0), &seek, true);
        assert_eq!(run_of(&narrow, BarItem::Seek).rect.width(), 200.0);
        // The row closes up: the song moves to where the buttons were, and
        // the free part lies over it, drawn after the row and taking its own
        // presses (see `draw_parts`).
        let free = Arranged::of(rect, &left, true);
        assert_eq!(run_of(&free, BarItem::Cover).rect.left(), rect.left());
    }

    /// A hidden part takes no room: the others close up and the seek bar
    /// grows by its room and a gap.
    #[test]
    fn a_hidden_part_takes_no_room() {
        let rect = bar(1248.0);
        let all = bar_default(TransportSide::Left);
        let whole = Arranged::of(rect, &all, true);
        let mut hidden = all.clone();
        for slot in hidden
            .iter_mut()
            .filter(|slot| slot.item == BarItem::Transport)
        {
            slot.shown = false;
        }
        let without = Arranged::of(rect, &hidden, true);
        assert!(!without.has(BarItem::Transport));
        assert_eq!(run_of(&without, BarItem::Cover).rect.left(), rect.left());
        let seek = |arranged: &Arranged| run_of(arranged, BarItem::Seek).rect.width();
        assert!((seek(&without) - seek(&whole) - transport_width() - PART_GAP).abs() < 1e-3);
        // Without its words the song is only its pieces.
        let mut wordless = all.clone();
        for slot in wordless
            .iter_mut()
            .filter(|slot| slot.item == BarItem::Words)
        {
            slot.shown = false;
        }
        let wordless = Arranged::of(rect, &wordless, true);
        let song = run_of(&wordless, BarItem::Cover);
        assert!(!song.items.contains(&BarItem::Words));
        assert!(song.rect.width() < run_of(&whole, BarItem::Cover).rect.width());
        // The percent box goes by its own setting.
        let boxless = Arranged::of(rect, &all, false);
        assert!(!boxless.has(BarItem::Percent));
        assert!(
            (run_of(&whole, BarItem::Mute).rect.width()
                - run_of(&boxless, BarItem::Mute).rect.width()
                - VOLUME_BOX_ROOM)
                .abs()
                < 1e-3
        );
        // Everything hidden draws nothing and never panics.
        let none: Vec<BarSlot> = all
            .iter()
            .map(|slot| BarSlot {
                shown: false,
                ..*slot
            })
            .collect();
        assert!(Arranged::of(rect, &none, false).runs.is_empty());
    }

    /// Without the seek bar in the row, a narrow bar's words give up room
    /// rather than run under the parts beside them; with it, as before.
    #[test]
    fn a_narrow_bar_without_its_seek_bar_keeps_its_parts_apart() {
        for side in [TransportSide::Left, TransportSide::Right] {
            for width in [600.0, 640.0, 700.0, 800.0] {
                for how in ["hidden", "free"] {
                    let rect = bar(width);
                    let mut slots = bar_default(side);
                    if how == "free" {
                        slots = freed(&slots, BarItem::Seek, 0.5);
                    } else {
                        for slot in slots.iter_mut().filter(|slot| slot.item == BarItem::Seek) {
                            slot.shown = false;
                        }
                    }
                    let arranged = Arranged::of(rect, &slots, true);
                    let row = arranged
                        .runs
                        .iter()
                        .filter(|run| !run.free)
                        .collect::<Vec<_>>();
                    for run in &row {
                        assert!(
                            run.rect.left() >= rect.left() - 1e-3
                                && run.rect.right() <= rect.right() + 1e-3,
                            "{side:?} {width} {how}: {run:?}"
                        );
                    }
                    for pair in row.windows(2) {
                        assert!(
                            pair[0].rect.right() <= pair[1].rect.left() + 1e-3,
                            "{side:?} {width} {how}: {:?} runs under {:?}",
                            pair[0],
                            pair[1]
                        );
                    }
                    // The words still show, beside the cover.
                    assert!(arranged.has(BarItem::Words), "{side:?} {width} {how}");
                    assert!(
                        !arranged.compact,
                        "{side:?} {width} {how}: {:?}",
                        arranged.runs
                    );
                }
            }
        }
    }

    /// A part dragged lands where it was let go, measured from where it was
    /// pressed, even when the drag is first seen past egui's threshold and a
    /// lifted finger leaves no place of its own.
    #[test]
    fn a_dragged_part_lands_from_where_it_was_pressed() {
        let mut app = super::super::glow_tests::test_app();
        app.settings.player_bar_snap = false;
        let rect = bar(1248.0);
        let slots = bar_default(TransportSide::Left);
        let arranged = Arranged::of(rect, &slots, true);
        let (_, outline, _) = arranged
            .outlines()
            .into_iter()
            .find(|(item, _, _)| *item == BarItem::Transport)
            .expect("drawn");
        let from = outline.center();
        let to = from + vec2(300.0, 0.0);
        let ctx = egui::Context::default();
        let button = |pos: egui::Pos2, pressed: bool| egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        for events in [
            vec![],
            vec![egui::Event::PointerMoved(from), button(from, true)],
            vec![egui::Event::PointerMoved(to)],
            vec![egui::Event::PointerMoved(to)],
            vec![button(to, false), egui::Event::PointerGone],
        ] {
            let mut output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(1280.0, 820.0))),
                    events,
                    ..Default::default()
                },
                |ui| overlay(&mut app, ui, &arranged, rect, &slots),
            );
            output.textures_delta.clear();
        }
        let saved = app.settings.player_bar_layout.clone().expect("dropped");
        let share = saved
            .iter()
            .find(|slot| slot.item == BarItem::Transport)
            .and_then(|slot| slot.free)
            .expect("left where it was dropped");
        let expected = free_share(rect, outline.width(), outline.center().x + 300.0);
        assert!((share - expected).abs() < 1e-4, "{share} {expected}");
        app.backend.shutdown();
    }

    /// Ticking and unticking keeps the default as no arrangement at all,
    /// and Reset shows everything again.
    #[test]
    fn hiding_and_resetting_keep_the_settings_tidy() {
        let mut settings = Settings::default();
        set_shown(&mut settings, BarItem::Heart, false);
        assert!(!shown(&settings, BarItem::Heart));
        assert!(settings.player_bar_layout.is_some());
        set_shown(&mut settings, BarItem::Heart, true);
        assert!(settings.player_bar_layout.is_none());
        set_shown(&mut settings, BarItem::Percent, false);
        assert!(!settings.volume_box && settings.player_bar_layout.is_none());
        set_shown(&mut settings, BarItem::Seek, false);
        reset(&mut settings);
        assert!(settings.volume_box && settings.player_bar_layout.is_none());
        assert!(BarItem::ALL.iter().all(|item| shown(&settings, *item)));
    }

    /// Round 183: the mute tile's outline holds the moon under it, so the
    /// two move as one; the stack stands inside the bar with the bar's gap
    /// between the tiles and as much clear above and below, and its outline
    /// in the row lies over no other, as it comes, moved and dropped, at the
    /// least, her and the most bar height.
    #[test]
    fn the_mute_outline_holds_the_moon_under_it() {
        use super::super::{STACK_CLEAR, STACK_GAP, TILE, stack_cells};
        let (least, most) = {
            let heights = crate::settings::PLAYER_BAR_HEIGHTS.1;
            (*heights.start(), *heights.end())
        };
        let all = bar_default(TransportSide::Left);
        let arrangements = [
            all.clone(),
            moved(&all, BarItem::Mute, Some(BarItem::Seek)),
            freed(&all, BarItem::Mute, 0.4),
        ];
        for height in [least, 88.0, 112.0, 153.25, most] {
            for width in [1888.0, 1248.0, 728.0] {
                let rect = Rect::from_min_size(pos2(16.0, 700.0), vec2(width, height));
                for slots in &arrangements {
                    let arranged = Arranged::of(rect, slots, true);
                    let column = run_of(&arranged, BarItem::Mute);
                    // The mute tile's room in its run: the run's last part
                    // but for the percent box after it.
                    let outlines = arranged.outlines();
                    let (_, outline, _) = outlines
                        .iter()
                        .find(|(item, ..)| *item == BarItem::Mute)
                        .copied()
                        .expect("the mute outline");
                    let room = Rect::from_x_y_ranges(outline.x_range(), column.rect.y_range());
                    let (mute, moon) = stack_cells(room);
                    let case = format!("{height} {width} {:?}", column.items);
                    assert!(outline.contains_rect(mute) && outline.contains_rect(moon), "{case}");
                    assert_eq!(mute.size(), moon.size(), "{case}");
                    assert_eq!(mute.center().x, moon.center().x, "{case}");
                    assert!((moon.top() - mute.bottom() - STACK_GAP).abs() < 1e-3, "{case}");
                    assert!(mute.top() >= rect.top() + STACK_CLEAR - 1e-3, "{case}");
                    assert!(moon.bottom() <= rect.bottom() - STACK_CLEAR + 1e-3, "{case}");
                    // Whole tiles once the bar has room for them.
                    if height >= 2.0 * TILE + STACK_GAP + 2.0 * STACK_CLEAR {
                        assert_eq!(mute.width(), TILE, "{case}");
                    }
                    // The stack's outline in the row clear of the others';
                    // one dropped where it is may lie over another, by
                    // design, as words gone over the seek bar do.
                    let row = outlines.iter().filter(|(.., free)| !free).collect::<Vec<_>>();
                    let others = |item: &BarItem| {
                        *item != BarItem::Mute && !(arranged.compact && *item == BarItem::Words)
                    };
                    for (a, first, _) in row.iter().filter(|(item, ..)| *item == BarItem::Mute) {
                        for (b, second, _) in row.iter().filter(|(item, ..)| others(item)) {
                            let both = first.intersect(*second);
                            assert!(
                                both.width() <= 0.0 || both.height() <= 0.0,
                                "{case}: {a:?} {first:?} lies over {b:?} {second:?}"
                            );
                        }
                    }
                }
            }
        }
    }
}
