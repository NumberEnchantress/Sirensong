//! More panes: pages side by side in the middle, after pane 1, each with
//! its own row, width and history. Those that do not fit scroll sideways.

use egui::{Align, Id, Layout, Rect, Sense, Stroke, pos2, vec2};

use crate::app::App;
use crate::i18n::gettext;
use crate::model::Action;
use crate::theme::{self, Icon};

/// The line between two panes, and the room either side of it to drag.
const DIVIDER: f32 = 1.0;
const DIVIDER_GRAB: f32 = 4.0;
const ROW_ICON: f32 = 19.0;

/// Where pane 1 was drawn last, for the page's grip to stand over it.
pub(super) fn middle_rect(ctx: &egui::Context) -> Option<Rect> {
    ctx.data(|data| data.get_temp::<Rect>(Id::new("pane-1-rect")))
}

/// The widths the extra panes are drawn at, and pane 1's in `room`.
pub(crate) fn widths(app: &App, room: f32) -> (f32, Vec<f32>) {
    let min = super::PAGE_MIN_WIDTH;
    let mut extra: Vec<f32> = app
        .extra_panes
        .iter()
        .map(|pane| pane.width.max(min))
        .collect();
    // Too wide together, they narrow alike, down to their least, before
    // any scrolls out of sight.
    let room_for_extra = room - min - DIVIDER * extra.len() as f32;
    let wanted: f32 = extra.iter().sum();
    if wanted > room_for_extra && wanted > 0.0 {
        let share = room_for_extra.max(0.0) / wanted;
        for width in &mut extra {
            *width = (*width * share).max(min);
        }
    }
    let taken: f32 = extra.iter().map(|width| width + DIVIDER).sum();
    ((room - taken).max(super::PAGE_MIN_WIDTH), extra)
}

/// Pane 1 and the panes after it, side by side.
pub(super) fn show(app: &mut App, ui: &mut egui::Ui) {
    let palette = app.palette;
    let room = ui.available_rect_before_wrap();
    let (middle, extra) = widths(app, room.width());
    let content = middle + extra.iter().map(|width| width + DIVIDER).sum::<f32>();
    egui::ScrollArea::horizontal()
        .id_salt("page-panes")
        .auto_shrink([false, false])
        .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::VisibleWhenNeeded)
        .show(ui, |ui| {
            let (area, _) =
                ui.allocate_exact_size(vec2(content, room.height()), Sense::hover());
            let clip = ui.clip_rect();
            let mut x = area.left();
            let pane_rect = |x: f32, width: f32| {
                Rect::from_min_size(pos2(x, area.top()), vec2(width, area.height()))
            };
            let first = pane_rect(x, middle);
            ui.ctx()
                .data_mut(|data| data.insert_temp(Id::new("pane-1-rect"), first.intersect(clip)));
            if first.intersects(clip) {
                let mut child =
                    ui.new_child(egui::UiBuilder::new().id_salt("pane-1").max_rect(first));
                child.set_clip_rect(first.intersect(clip));
                super::middle_pane(app, &mut child);
            }
            x += middle;
            for (index, width) in extra.into_iter().enumerate() {
                let line = Rect::from_min_size(pos2(x, area.top()), vec2(DIVIDER, area.height()));
                let grab = ui.interact(
                    line.expand2(vec2(DIVIDER_GRAB, 0.0)),
                    Id::new(("pane-divider", index)),
                    Sense::drag(),
                );
                let colour = if grab.hovered() || grab.dragged() {
                    palette.accent
                } else {
                    palette.outline
                };
                ui.painter().rect_filled(line, 0.0, colour);
                if grab.hovered() || grab.dragged() {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
                }
                if grab.dragged()
                    && let Some(pane) = app.extra_panes.get_mut(index)
                {
                    // The line is the pane's left edge: dragged left, it widens.
                    pane.width = (width - grab.drag_delta().x).max(super::PAGE_MIN_WIDTH);
                }
                if grab.drag_stopped() {
                    app.session_dirty = true;
                }
                x += DIVIDER;
                let rect = pane_rect(x, width);
                if rect.intersects(clip) {
                    let mut child = ui.new_child(
                        egui::UiBuilder::new()
                            .id_salt(("page-pane", index))
                            .max_rect(rect),
                    );
                    child.set_clip_rect(rect.intersect(clip));
                    extra_pane(app, &mut child, index);
                }
                x += width;
            }
        });
}

/// Extra pane `index`: its row, and its page under it.
fn extra_pane(app: &mut App, ui: &mut egui::Ui, index: usize) {
    let palette = app.palette;
    // The pane a list's keys are for is marked, as there may be many.
    if app.extra_pane_keys == Some(index) {
        let rect = ui.max_rect();
        ui.painter().line_segment(
            [rect.left_top(), rect.right_top()],
            Stroke::new(2.0, palette.accent),
        );
    }
    ui.add_space(4.0);
    row(app, ui, index);
    ui.add_space(4.0);
    let rest = ui.available_rect_before_wrap();
    let mut child = ui.new_child(egui::UiBuilder::new().id_salt("page").max_rect(rest));
    child.set_clip_rect(rest.intersect(ui.clip_rect()));
    app.with_extra_page(index, |app| super::page_view(app, &mut child));
    ui.advance_cursor_after_rect(ui.available_rect_before_wrap());
}

/// The buttons over extra pane `index`: back, forward, move and close.
fn row(app: &mut App, ui: &mut egui::Ui, index: usize) {
    let palette = app.palette;
    let locale = app.locale;
    let count = app.extra_panes.len();
    ui.horizontal(|ui| {
        ui.add_space(6.0);
        ui.spacing_mut().item_spacing.x = 2.0;
        let button = |ui: &mut egui::Ui, icon, enabled: bool, label: &str| {
            ui.add_enabled_ui(enabled, |ui| {
                theme::icon_button(
                    ui,
                    icon,
                    ROW_ICON,
                    if enabled {
                        palette.secondary
                    } else {
                        palette.dim
                    },
                    palette.text,
                    label,
                )
                .clicked()
            })
            .inner
        };
        let (back, forward) = app
            .in_extra_pane(index, |app| (app.can_go_back(), app.can_go_forward()))
            .unwrap_or_default();
        if button(ui, Icon::ChevronLeft, back, &gettext(locale, "Back")) {
            app.actions
                .push(Action::InPane(index, Box::new(Action::Back)));
        }
        if button(ui, Icon::ChevronRight, forward, &gettext(locale, "Forward")) {
            app.actions
                .push(Action::InPane(index, Box::new(Action::Forward)));
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            // Translators: Button over a page in a pane of its own: closes that pane.
            if button(ui, Icon::X, true, &gettext(locale, "Close this pane")) {
                app.actions.push(Action::CloseExtraPane(index));
            }
            // Translators: Button over a page in a pane of its own: it changes places with the pane to its right.
            if button(ui, Icon::ArrowRight, index + 1 < count, &gettext(locale, "Move right")) {
                app.actions.push(Action::MoveExtraPane {
                    from: index,
                    to: index + 1,
                });
            }
            // Translators: Button over a page in a pane of its own: it changes places with the pane to its left.
            if button(ui, Icon::ArrowLeft, index > 0, &gettext(locale, "Move left")) {
                app.actions.push(Action::MoveExtraPane {
                    from: index,
                    to: index - 1,
                });
            }
        });
    });
}
