//! Editing lyrics by hand (round 184): the editor that takes the lyrics
//! pane's place while it is open, and its bar of buttons.
//!
//! Each line is a time box, as typed, and its words. Every change is kept
//! at once ([`App::lyrics_edit_changed`]). Enter splits a line, Backspace at
//! its start joins it to the line above and Delete at its end the line
//! below; Up and Down go to the line above or below at about the same
//! letter. Undo and Redo, by button or key, go back over everything done to
//! the song while it is on show. Escape leaves the line, not the editor.
//! Nothing here follows the song or scrolls by itself: it scrolls only to
//! bring the box the caret goes to into view.

use egui::text::{CCursor, CCursorRange};
use egui::{Align, Color32, FontId, Frame, Key, Margin, Modifiers, Sense, Stroke};

use super::widgets;
use crate::app::App;
use crate::i18n::{gettext, pgettext};
use crate::lyrics_edit::{Caret, EditLine, Field, Problem, Session, TimeCheck, check_times};
use crate::theme::{self, Palette};

/// The time box's width, for `1:23.45` and a little more.
const TIME_WIDTH: f32 = 74.0;
/// The words' size in the editor.
const TEXT_SIZE: f32 = 16.0;

/// The box of line `line`.
pub(crate) fn field_id(line: usize, field: Field) -> egui::Id {
    egui::Id::new("lyrics-edit").with(line).with(field)
}

/// The edit bar's buttons, right to left as they read left to right:
/// Undo, Show original (Show edit), Reset, Done.
pub(super) fn bar(app: &mut App, ui: &mut egui::Ui) {
    let palette = app.palette;
    let locale = app.locale;
    let Some(session) = app.lyrics_edit.as_ref() else {
        return;
    };
    let (can_undo, edited, showing_original) = (
        session.can_undo(),
        session.record.is_edited(),
        session.show_original,
    );
    let show_label = if showing_original {
        pgettext(locale, "lyrics edit", "Show edit")
    } else {
        pgettext(locale, "lyrics edit", "Show original")
    };
    if pill(ui, &palette, &gettext(locale, "Done"), true, true).clicked() {
        app.close_lyrics_editor();
        ui.ctx().memory_mut(|memory| memory.stop_text_input());
        return;
    }
    let reset = pill(ui, &palette, &gettext(locale, "Reset"), false, edited);
    let show = pill(ui, &palette, &show_label, false, edited || showing_original);
    let undo = pill(ui, &palette, &gettext(locale, "Undo"), false, can_undo);
    let Some(session) = app.lyrics_edit.as_mut() else {
        return;
    };
    if reset.clicked() {
        session.confirm_reset = true;
    }
    if show.clicked() {
        session.show_original = !session.show_original;
        session.confirm_reset = false;
    }
    if undo.clicked() && session.undo() {
        app.lyrics_edit_changed();
    }
}

/// A small pill button, the accent's when `primary`.
fn pill(
    ui: &mut egui::Ui,
    palette: &Palette,
    label: &str,
    primary: bool,
    enabled: bool,
) -> egui::Response {
    let font = if primary {
        theme::bold(13.0)
    } else {
        theme::regular(13.0)
    };
    let color = match (primary, enabled) {
        (true, _) => palette.on_accent,
        (false, true) => palette.text,
        (false, false) => palette.dim,
    };
    let galley = ui.painter().layout_no_wrap(label.to_owned(), font, color);
    let size = galley.size() + egui::vec2(22.0, 10.0);
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, response) = ui.allocate_exact_size(size, sense);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, enabled, label));
    if ui.is_rect_visible(rect) {
        let radius = rect.height() / 2.0;
        let hovered = enabled && response.hovered();
        if primary {
            let fill = if hovered {
                palette.accent_hover
            } else {
                palette.accent
            };
            ui.painter().rect_filled(rect, radius, fill);
        } else {
            let fill = if hovered {
                palette.surface_hover
            } else {
                palette.surface
            };
            ui.painter().rect_filled(rect, radius, fill);
            ui.painter().rect_stroke(
                rect,
                radius,
                Stroke::new(1.0, palette.outline),
                egui::StrokeKind::Inside,
            );
        }
        ui.painter()
            .galley(rect.center() - galley.size() / 2.0, galley, color);
    }
    theme::focus_ring(ui, &response);
    response
}

/// Words for what is wrong with a time.
fn problem_text(locale: crate::i18n::Locale, problem: Problem) -> String {
    let text = match problem {
        Problem::NotATime => pgettext(locale, "lyrics edit", "not a time"),
        Problem::PastTheEnd => pgettext(locale, "lyrics edit", "past the song's end"),
        Problem::BeforeAbove => pgettext(locale, "lyrics edit", "time before the line above"),
        Problem::AfterBelow => pgettext(locale, "lyrics edit", "time after the line below"),
    };
    text.into_owned()
}

/// What the keys did before the boxes saw them.
enum KeyOp {
    Undo,
    Redo,
    JoinAbove(usize),
    JoinBelow(usize),
    Go(Caret),
}

/// Undo and Redo, unless another text box (Search, a name being changed)
/// has the focus and keeps them for its own text; then the keys that move
/// between lines from the box that has the focus. Taken before any of the
/// editor's boxes sees them, so a box's own Undo never runs.
fn keys(ctx: &egui::Context, lines: &[EditLine]) -> Option<KeyOp> {
    let ours = focused(ctx, lines.len());
    if ctx.text_edit_focused() && ours.is_none() {
        return None;
    }
    let (undo, redo) = ctx.input_mut(|input| {
        let redo = input.consume_key(Modifiers::COMMAND | Modifiers::SHIFT, Key::Z)
            || input.consume_key(Modifiers::COMMAND, Key::Y);
        let undo = input.consume_key(Modifiers::COMMAND, Key::Z);
        (undo, redo)
    });
    if redo {
        return Some(KeyOp::Redo);
    }
    if undo {
        return Some(KeyOp::Undo);
    }
    let (line, field) = ours?;
    let id = field_id(line, field);
    let range = egui::TextEdit::load_state(ctx, id)
        .and_then(|state| state.cursor.char_range())
        .unwrap_or_default();
    let at = usize::from(range.primary.index);
    let empty = range.is_empty();
    let length = match field {
        Field::Text => lines[line].text.chars().count(),
        Field::Time => lines[line].time.chars().count(),
    };
    ctx.input_mut(|input| {
        if field == Field::Text && empty && at == 0 && line > 0 {
            for modifiers in [Modifiers::NONE, Modifiers::COMMAND] {
                if input.consume_key(modifiers, Key::Backspace) {
                    return Some(KeyOp::JoinAbove(line));
                }
            }
        }
        if field == Field::Text && empty && at >= length && line + 1 < lines.len() {
            for modifiers in [Modifiers::NONE, Modifiers::COMMAND] {
                if input.consume_key(modifiers, Key::Delete) {
                    return Some(KeyOp::JoinBelow(line));
                }
            }
        }
        if line > 0 && input.consume_key(Modifiers::NONE, Key::ArrowUp) {
            return Some(KeyOp::Go(Caret {
                line: line - 1,
                field,
                char: at,
            }));
        }
        if line + 1 < lines.len() && input.consume_key(Modifiers::NONE, Key::ArrowDown) {
            return Some(KeyOp::Go(Caret {
                line: line + 1,
                field,
                char: at,
            }));
        }
        None
    })
}

/// The box with the focus, of `count` lines.
fn focused(ctx: &egui::Context, count: usize) -> Option<(usize, Field)> {
    let focus = ctx.memory(|memory| memory.focused())?;
    (0..count)
        .flat_map(|line| [(line, Field::Text), (line, Field::Time)])
        .find(|(line, field)| field_id(*line, *field) == focus)
}

/// Puts the caret where `place` says, if it is in this box: the focus and
/// the letter. Says whether it did.
fn place_caret(ctx: &egui::Context, place: &mut Option<Caret>, line: usize, field: Field) -> bool {
    let Some(caret) = place.filter(|caret| caret.line == line && caret.field == field) else {
        return false;
    };
    *place = None;
    let id = field_id(line, field);
    ctx.memory_mut(|memory| memory.request_focus(id));
    let mut state = egui::TextEdit::load_state(ctx, id).unwrap_or_default();
    state
        .cursor
        .set_char_range(Some(CCursorRange::one(CCursor::new(caret.char))));
    egui::TextEdit::store_state(ctx, id, state);
    true
}

/// A box the caret was just put in, or that took the focus, is scrolled
/// into view: egui doesn't, and the keys would type where no one can see.
/// The reader asked for it, so it is not following the song.
fn into_view(placed: bool, response: &egui::Response) {
    if placed || response.gained_focus() {
        response.scroll_to_me(None);
    }
}

/// The editor, in the lyrics pane's place.
pub(super) fn editor(app: &mut App, ui: &mut egui::Ui) {
    let Some(mut session) = app.lyrics_edit.take() else {
        return;
    };
    let changed = editor_of(app, &mut session, ui);
    app.lyrics_edit = Some(session);
    if changed {
        app.lyrics_edit_changed();
        ui.ctx().request_repaint();
    }
}

fn editor_of(app: &App, session: &mut Session, ui: &mut egui::Ui) -> bool {
    let palette = app.palette;
    let locale = app.locale;
    let ctx = ui.ctx().clone();
    let mut changed = false;
    if session.confirm_reset {
        changed |= confirm_reset(app, session, ui);
    }
    if session.show_original {
        original(app, session, ui);
        return changed;
    }
    match keys(&ctx, &session.record.shown_lines()) {
        Some(KeyOp::Undo) => changed |= session.undo(),
        Some(KeyOp::Redo) => changed |= session.redo(),
        Some(KeyOp::JoinAbove(line)) => changed |= session.join_above(line),
        Some(KeyOp::JoinBelow(line)) => changed |= session.join_below(line),
        Some(KeyOp::Go(caret)) => {
            let lines = session.record.shown_lines();
            let length = match caret.field {
                Field::Text => lines[caret.line].text.chars().count(),
                Field::Time => lines[caret.line].time.chars().count(),
            };
            session.place = Some(Caret {
                char: caret.char.min(length),
                ..caret
            });
        }
        None => {}
    }
    let lines = session.record.shown_lines();
    let checks = check_times(&lines, session.record.duration_ms);
    let chosen = focused(&ctx, lines.len())
        .map(|(line, _)| line)
        .or(session.place.map(|caret| caret.line));
    if session.place.is_some_and(|caret| caret.line >= lines.len()) {
        session.place = None;
    }
    // The caret goes where it was to go as this frame began. An edit in
    // this frame says where it goes next, in the next: the rows after it
    // are drawn from the lines as they were, and a box given the focus now
    // would take the key that made the edit again (Enter, say, once in
    // each row below).
    let mut placing = session.place.take();
    egui::ScrollArea::vertical()
        .id_salt("lyrics-edit-scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.add_space(4.0);
            for (index, line) in lines.iter().enumerate() {
                changed |= row(
                    app,
                    session,
                    &mut placing,
                    ui,
                    index,
                    line,
                    checks[index],
                    chosen == Some(index),
                );
            }
            ui.add_space(2.0);
            let new_line = Frame::new()
                .inner_margin(Margin::symmetric(8, 6))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.add_space(TIME_WIDTH + 12.0 + 8.0);
                        ui.add(
                            egui::Label::new(
                                egui::RichText::new(pgettext(
                                    locale,
                                    "lyrics edit",
                                    "+ new line (Enter)",
                                ))
                                .font(theme::regular(15.0))
                                .color(palette.dim),
                            )
                            .sense(Sense::click()),
                        )
                    })
                    .inner
                })
                .inner;
            if new_line.clicked() {
                changed |= session.add_line();
            }
            ui.add_space(24.0);
        });
    if session.place.is_none() {
        session.place = placing;
    }
    // The line the caret left: emptied, it goes.
    let now = focused(&ctx, lines.len());
    if let Some(before) = session.caret
        && now.map(|(line, _)| line) != Some(before.line)
        && session.place.is_none()
        && before.line < lines.len()
        && session.left(before.line)
    {
        changed = true;
        if let Some((line, field)) = now
            && line > before.line
        {
            let char = caret_in(&ctx, line, field).unwrap_or(0);
            session.place = Some(Caret {
                line: line - 1,
                field,
                char,
            });
            session.caret = session.place;
        }
    }
    // An edit this frame that added or took away lines has put the caret
    // where it goes ([`Session::caret`]); the box it was in is not left.
    if session.place.is_none() {
        session.caret = now.map(|(line, field)| Caret {
            line,
            field,
            char: caret_in(&ctx, line, field).unwrap_or(0),
        });
    }
    if session.place.is_some() {
        ctx.request_repaint();
    }
    changed
}

/// Where the caret is in a box, in letters.
fn caret_in(ctx: &egui::Context, line: usize, field: Field) -> Option<usize> {
    egui::TextEdit::load_state(ctx, field_id(line, field))?
        .cursor
        .char_range()
        .map(|range| usize::from(range.primary.index))
}

/// One line: its time box, its words, and what is to be said about it.
#[allow(clippy::too_many_arguments)]
fn row(
    app: &App,
    session: &mut Session,
    placing: &mut Option<Caret>,
    ui: &mut egui::Ui,
    index: usize,
    line: &EditLine,
    check: TimeCheck,
    chosen: bool,
) -> bool {
    let palette = app.palette;
    let locale = app.locale;
    let ctx = ui.ctx().clone();
    let mut changed = false;
    let bad = match check {
        TimeCheck::Bad(problem) => Some(problem),
        _ => None,
    };
    let mark = match bad {
        Some(problem) => Some((problem_text(locale, problem), palette.danger)),
        None if session.record.lines.is_some() && session.record.line_edited(line) => Some((
            pgettext(locale, "lyrics edit", "edited").into_owned(),
            palette.secondary.gamma_multiply(0.7),
        )),
        None => None,
    };
    Frame::new()
        .inner_margin(Margin::symmetric(8, 5))
        .corner_radius(8)
        .fill(if chosen {
            palette.accent.gamma_multiply(0.10)
        } else {
            Color32::TRANSPARENT
        })
        .stroke(if chosen {
            Stroke::new(1.5, palette.accent)
        } else {
            Stroke::NONE
        })
        .show(ui, |ui| {
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 12.0;
                let mut time = line.time.clone();
                let placed = place_caret(&ctx, placing, index, Field::Time);
                let (fill, edge, color) = match bad {
                    Some(_) => (
                        palette.danger.gamma_multiply(0.12),
                        palette.danger,
                        palette.danger,
                    ),
                    None if chosen => (palette.surface, palette.accent, palette.text),
                    None => (palette.surface, palette.outline, palette.secondary),
                };
                let response = Frame::new()
                    .fill(fill)
                    .stroke(Stroke::new(1.0, edge))
                    .corner_radius(6)
                    .inner_margin(Margin::symmetric(6, 3))
                    .show(ui, |ui| {
                        widgets::text_edit(
                            ui,
                            locale,
                            egui::TextEdit::singleline(&mut time)
                                .id(field_id(index, Field::Time))
                                .font(FontId::monospace(14.0))
                                .text_color(color)
                                .hint_text(
                                    egui::RichText::new("-:--.--")
                                        .font(FontId::monospace(14.0))
                                        .color(palette.dim),
                                )
                                .frame(Frame::NONE)
                                .margin(Margin::ZERO)
                                .desired_width(TIME_WIDTH)
                                .horizontal_align(Align::Max)
                                .char_limit(16),
                        )
                    })
                    .inner;
                into_view(placed, &response);
                if response.changed() {
                    changed |= session.set_time(index, &time);
                }
                let mark = mark.map(|(text, color)| {
                    ui.painter()
                        .layout_no_wrap(text, theme::regular(11.5), color)
                });
                let room = mark
                    .as_ref()
                    .map_or(0.0, |galley| galley.size().x + ui.spacing().item_spacing.x);
                let mut text = line.text.clone();
                let placed = place_caret(&ctx, placing, index, Field::Text);
                let id = field_id(index, Field::Text);
                let response = widgets::text_edit(
                    ui,
                    locale,
                    egui::TextEdit::multiline(&mut text)
                        .id(id)
                        .font(theme::regular(TEXT_SIZE))
                        .text_color(palette.text)
                        .frame(Frame::NONE)
                        .margin(Margin::symmetric(2, 3))
                        .desired_rows(1)
                        .desired_width((ui.available_width() - room).max(40.0)),
                );
                into_view(placed, &response);
                if response.changed() {
                    let caret = caret_in(&ctx, index, Field::Text).unwrap_or(0);
                    changed |= session.set_text(index, &text, caret);
                }
                if let Some(galley) = mark {
                    ui.add_space(0.0);
                    let (rect, _) = ui.allocate_exact_size(
                        egui::vec2(galley.size().x, response.rect.height()),
                        Sense::hover(),
                    );
                    let at = egui::pos2(rect.left(), rect.center().y - galley.size().y / 2.0);
                    ui.painter().galley(at, galley, palette.text);
                }
            });
        });
    changed
}

/// Reset's one question: put the original back?
fn confirm_reset(app: &App, session: &mut Session, ui: &mut egui::Ui) -> bool {
    let palette = app.palette;
    let locale = app.locale;
    let mut changed = false;
    Frame::new()
        .fill(palette.surface)
        .stroke(Stroke::new(1.0, palette.outline))
        .corner_radius(8)
        .inner_margin(Margin::symmetric(10, 8))
        .show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                theme::text(
                    ui,
                    pgettext(
                        locale,
                        "lyrics edit",
                        "Put the lyrics back as they were found? Undo brings your edit back.",
                    ),
                    theme::regular(13.0),
                    palette.text,
                );
                if pill(ui, &palette, &gettext(locale, "Reset"), true, true).clicked() {
                    changed = session.reset();
                }
                if pill(ui, &palette, &gettext(locale, "Cancel"), false, true).clicked() {
                    session.confirm_reset = false;
                }
            });
        });
    ui.add_space(6.0);
    changed
}

/// The lyrics as they were found, to read and not to change.
fn original(app: &App, session: &Session, ui: &mut egui::Ui) {
    let palette = app.palette;
    let locale = app.locale;
    theme::text(
        ui,
        pgettext(locale, "lyrics edit", "The lyrics as they were found"),
        theme::semibold(13.0),
        palette.secondary,
    );
    ui.add_space(6.0);
    let lines = session
        .record
        .original
        .lyrics
        .as_ref()
        .map(|lyrics| lyrics.lines.clone())
        .unwrap_or_default();
    egui::ScrollArea::vertical()
        .id_salt("lyrics-original-scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            if lines.is_empty() {
                theme::text(
                    ui,
                    gettext(locale, "No lyrics found for this track."),
                    theme::regular(14.0),
                    palette.secondary,
                );
            }
            for line in &lines {
                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing.x = 12.0;
                    let time = line
                        .at_ms
                        .map(crate::lyrics_edit::format_time)
                        .unwrap_or_default();
                    let (rect, _) = ui
                        .allocate_exact_size(egui::vec2(TIME_WIDTH + 12.0, 20.0), Sense::hover());
                    ui.painter().text(
                        rect.right_center() - egui::vec2(6.0, 0.0),
                        egui::Align2::RIGHT_CENTER,
                        time,
                        FontId::monospace(14.0),
                        palette.dim,
                    );
                    ui.add(
                        egui::Label::new(
                            egui::RichText::new(&line.text)
                                .font(theme::regular(TEXT_SIZE))
                                .color(palette.secondary),
                        )
                        .wrap(),
                    );
                });
                ui.add_space(6.0);
            }
        });
}
