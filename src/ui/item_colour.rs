//! Color…: a folder's or a playlist's colour of its own, chosen in a small
//! panel beside it, for the map and the Library to draw it in (round 170).
//! What lies inside a folder with a colour of its own follows it in shades,
//! unless it has its own too.

use egui::{Color32, CornerRadius, Rect, Sense, Stroke, vec2};

use crate::app::App;
use crate::i18n::{gettext, pgettext};
use crate::model::Action;
use crate::theme::{self, Icon};

/// How wide the panel's contents are: the colour square's side.
const WIDTH: f32 = 236.0;

/// The panel while it is open, kept in the context's memory.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Open {
    /// Where its colour is kept in the settings: `folder:` and the
    /// folder's id, or the playlist's URI.
    pub(crate) key: String,
    /// Its name, for the title.
    pub(crate) name: String,
    /// What it opened beside.
    pub(crate) anchor: Rect,
    /// The colour the map gives it with none of its own, shown until one
    /// is chosen.
    automatic: Option<Color32>,
    /// The frame it opened in, whose press never closes it.
    frame: u64,
}

/// How long Paste waits for the clipboard, in seconds.
const PASTE_WAIT: f64 = 1.0;

fn panel_id() -> egui::Id {
    egui::Id::new("item-colour-panel")
}

/// The settings key of a folder's colour.
pub(crate) fn folder_key(id: &str) -> String {
    format!("folder:{id}")
}

/// Whether a row with `uri` may have a colour of its own: a playlist's.
/// Albums, artists and podcasts take none, nor do Liked Songs and Local
/// Files, which have no URI of a playlist.
pub(crate) fn takes_colour(uri: &str) -> bool {
    uri.starts_with("spotify:playlist:")
}

/// `#RRGGBB`, as the settings keep a colour.
pub(crate) fn hex(colour: Color32) -> String {
    let [r, g, b, _] = colour.to_srgba_unmultiplied();
    format!("#{r:02X}{g:02X}{b:02X}")
}

/// A colour typed or pasted as `#RGB`, `#RRGGBB` or `#RRGGBBAA`, the `#`
/// optional; any alpha is let go, as the colours here are opaque.
pub(crate) fn parse_colour(text: &str) -> Option<Color32> {
    let text = text.trim();
    let digits = text.strip_prefix('#').unwrap_or(text);
    if !digits.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    let digits = match digits.len() {
        3 => digits.chars().flat_map(|c| [c, c]).collect(),
        6 | 8 => digits[..6].to_string(),
        _ => return None,
    };
    theme::parse_hex(&digits).map(Color32::to_opaque)
}

/// The panel that is open, if one is.
pub(crate) fn open_now(ctx: &egui::Context) -> Option<Open> {
    ctx.data(|data| data.get_temp::<Open>(panel_id()))
}

/// Where the viewport and frame the panel was last drawn in are kept.
fn drawn_id() -> egui::Id {
    panel_id().with("drawn")
}

/// Whether the panel is open and on screen in this viewport: drawn in this
/// frame or the one before. One left open where nothing draws it takes no
/// keys from the rest of the window.
pub(crate) fn shown(ctx: &egui::Context) -> bool {
    open_now(ctx).is_some()
        && ctx
            .data(|data| data.get_temp::<(egui::ViewportId, u64)>(drawn_id()))
            .is_some_and(|(viewport, frame)| {
                viewport == ctx.viewport_id() && frame + 1 >= ctx.cumulative_frame_nr()
            })
}

/// Closes the panel, if one is open, as Escape would, where nothing will
/// draw it: signed out, or while the window is given over to something
/// else.
pub(crate) fn close_if_open(app: &mut App, ctx: &egui::Context) {
    if let Some(open) = open_now(ctx) {
        let own = super::playlist_map::own_colour(&app.settings, &open.key);
        close(app, ctx, own);
    }
}

/// Opens the panel for the folder or playlist kept under `key`, named
/// `name`, beside `anchor`. One already open closes first, as Done would.
pub(crate) fn open(app: &mut App, ctx: &egui::Context, key: String, name: String, anchor: Rect) {
    close_if_open(app, ctx);
    let automatic = super::playlist_map::automatic_colour(app, &key);
    let open = Open {
        key,
        name,
        anchor,
        automatic,
        frame: ctx.cumulative_frame_nr(),
    };
    ctx.data_mut(|data| {
        data.remove::<String>(panel_id().with("hex"));
        data.remove::<f64>(panel_id().with("paste"));
        data.insert_temp(panel_id(), open);
    });
}

/// "Color…" in a folder's or a playlist's menu, kept under `key`: opens
/// the panel beside what was clicked, or, for a folder's `band` on the
/// map, which fills more than a row, beside the menu.
pub(crate) fn menu_item(
    app: &mut App,
    ui: &mut egui::Ui,
    response: &egui::Response,
    key: String,
    name: &str,
    band: bool,
) {
    // Translators: In a folder's or a playlist's menu: opens a panel that
    // chooses the color it is drawn in on the map and in the Library.
    let label = gettext(app.locale, "Color…");
    if super::widgets::menu_item(ui, &app.palette, Some(Icon::Brush), &label) {
        let anchor = if band { ui.min_rect() } else { response.rect };
        open(app, ui.ctx(), key, name.to_string(), anchor);
    }
}

/// Closes the panel, keeping its colour, `chosen`, which goes first among
/// the recent ones.
fn close(app: &mut App, ctx: &egui::Context, chosen: Option<Color32>) {
    if let Some(colour) = chosen {
        app.actions.push(Action::RememberColour(hex(colour)));
    }
    ctx.data_mut(|data| {
        data.remove::<Open>(panel_id());
        data.remove::<String>(panel_id().with("hex"));
        data.remove::<f64>(panel_id().with("paste"));
        data.remove::<(egui::ViewportId, u64)>(drawn_id());
        data.remove::<(Color32, egui::ecolor::HsvaGamma)>(panel_id().with("hsv"));
    });
}

/// A small square of `colour`, ringed while it is the one chosen.
fn swatch(
    ui: &mut egui::Ui,
    palette: &theme::Palette,
    colour: Color32,
    chosen: bool,
    label: &str,
) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(vec2(22.0, 22.0), Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, label));
    if ui.is_rect_visible(rect) {
        ui.painter()
            .rect_filled(rect.shrink(2.0), CornerRadius::same(4), colour);
        if chosen || response.hovered() {
            ui.painter().rect_stroke(
                rect,
                CornerRadius::same(5),
                Stroke::new(1.5, palette.text),
                egui::StrokeKind::Inside,
            );
        }
    }
    theme::focus_ring(ui, &response);
    response
}

/// The colour square, saturation across and brightness up, and the hue
/// bar under it, as egui's own colour picker draws them, without its
/// number fields. The hue is kept while the colour has none to show, at
/// grey, white or black. True when `colour` changed.
fn colour_square(
    ui: &mut egui::Ui,
    palette: &theme::Palette,
    locale: crate::i18n::Locale,
    colour: &mut Color32,
) -> bool {
    use egui::ecolor::HsvaGamma;
    const STEPS: u32 = 16;
    let id = panel_id().with("hsv");
    let mut hsv = ui
        .data(|data| data.get_temp::<(Color32, HsvaGamma)>(id))
        .filter(|(held, _)| held == colour)
        .map_or_else(|| HsvaGamma::from(*colour), |(_, hsv)| hsv);
    let before = hsv;
    let along = |at: f32, from: f32, to: f32| ((at - from) / (to - from)).clamp(0.0, 1.0);

    let (square, response) = ui.allocate_exact_size(vec2(WIDTH, 150.0), Sense::click_and_drag());
    // Translators: For screen readers: the square in the panel Color…
    // opens, where a color's saturation runs across and its brightness up.
    let label = gettext(locale, "Saturation and brightness");
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Other, true, &label));
    if let Some(at) = response.interact_pointer_pos() {
        hsv.s = along(at.x, square.left(), square.right());
        hsv.v = along(at.y, square.bottom(), square.top());
    }
    let (bar, response) = ui.allocate_exact_size(vec2(WIDTH, 14.0), Sense::click_and_drag());
    // Translators: For screen readers: the rainbow bar in the panel
    // Color… opens, which chooses the color's hue.
    let label = gettext(locale, "Hue");
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Slider, true, &label));
    if let Some(at) = response.interact_pointer_pos() {
        hsv.h = along(at.x, bar.left(), bar.right());
    }
    hsv.a = 1.0;
    if ui.is_rect_visible(square.union(bar)) {
        let painter = ui.painter();
        let mut mesh = egui::Mesh::default();
        for row in 0..=STEPS {
            for column in 0..=STEPS {
                let (s, v) = (column as f32 / STEPS as f32, row as f32 / STEPS as f32);
                let at = egui::pos2(
                    square.left() + square.width() * s,
                    square.bottom() - square.height() * v,
                );
                mesh.colored_vertex(at, HsvaGamma { s, v, ..hsv }.into());
                if row < STEPS && column < STEPS {
                    let corner = row * (STEPS + 1) + column;
                    mesh.add_triangle(corner, corner + 1, corner + STEPS + 1);
                    mesh.add_triangle(corner + 1, corner + STEPS + 1, corner + STEPS + 2);
                }
            }
        }
        let mut hues = egui::Mesh::default();
        for step in 0..=STEPS * 2 {
            let h = step as f32 / (STEPS * 2) as f32;
            let x = bar.left() + bar.width() * h;
            let hue: Color32 = HsvaGamma {
                h,
                s: 1.0,
                v: 1.0,
                a: 1.0,
            }
            .into();
            hues.colored_vertex(egui::pos2(x, bar.top()), hue);
            hues.colored_vertex(egui::pos2(x, bar.bottom()), hue);
            if step < STEPS * 2 {
                let first = step * 2;
                hues.add_triangle(first, first + 1, first + 2);
                hues.add_triangle(first + 1, first + 2, first + 3);
            }
        }
        painter.add(egui::Shape::mesh(mesh));
        painter.add(egui::Shape::mesh(hues));
        painter.rect_stroke(
            square,
            CornerRadius::ZERO,
            Stroke::new(1.0, palette.outline),
            egui::StrokeKind::Inside,
        );
        let picked: Color32 = hsv.into();
        let ring = |fill: Color32| {
            if egui::Rgba::from(fill).intensity() > 0.5 {
                Color32::BLACK
            } else {
                Color32::WHITE
            }
        };
        painter.circle(
            egui::pos2(
                square.left() + square.width() * hsv.s,
                square.bottom() - square.height() * hsv.v,
            ),
            7.0,
            picked,
            Stroke::new(2.0, ring(picked)),
        );
        let hue: Color32 = HsvaGamma {
            s: 1.0,
            v: 1.0,
            ..hsv
        }
        .into();
        painter.circle(
            egui::pos2(bar.left() + bar.width() * hsv.h, bar.center().y),
            9.0,
            hue,
            Stroke::new(2.0, Color32::WHITE),
        );
    }
    let changed = hsv != before;
    if changed {
        *colour = Color32::from(hsv).to_opaque();
    }
    ui.data_mut(|data| data.insert_temp(id, (*colour, hsv)));
    changed
}

/// The panel, while one is open: the colour square and hue bar, the hex
/// field with Copy and Paste, the colours last chosen, Back to automatic
/// and Done. A colour shows as it is chosen, live; Escape or a press
/// outside keeps it, as Done does.
pub(crate) fn show(app: &mut App, ctx: &egui::Context) {
    let Some(open) = open_now(ctx) else {
        return;
    };
    let palette = app.palette;
    let locale = app.locale;
    let own = super::playlist_map::own_colour(&app.settings, &open.key);
    let colour = own.or(open.automatic).unwrap_or(palette.accent);
    let mut chosen: Option<Color32> = None;
    let (mut done, mut automatic) = (false, false);
    // What Paste asks the clipboard for comes back a frame or two later as
    // a paste event. The first paste within a second of asking is the
    // panel's; with none by then, a later paste is not.
    let paste_id = panel_id().with("paste");
    let now = ctx.input(|input| input.time);
    if let Some(asked) = ctx.data(|data| data.get_temp::<f64>(paste_id)) {
        let pasted = ctx.input(|input| {
            input.events.iter().find_map(|event| match event {
                egui::Event::Paste(text) => Some(parse_colour(text)),
                _ => None,
            })
        });
        if let Some(pasted) = pasted {
            ctx.data_mut(|data| data.remove::<f64>(paste_id));
            chosen = pasted;
        } else if now - asked > PASTE_WAIT {
            ctx.data_mut(|data| data.remove::<f64>(paste_id));
        } else {
            ctx.request_repaint();
        }
    }
    let (position, pivot) = super::widgets::beside(open.anchor, ctx.content_rect());
    let area = egui::Area::new(panel_id())
        .order(egui::Order::Foreground)
        .fixed_pos(position)
        .pivot(pivot)
        .constrain_to(ctx.content_rect().shrink(8.0))
        .show(ctx, |ui| {
            super::widgets::menu_frame(&palette).show(ui, |ui| {
                ui.set_width(WIDTH);
                ui.add_space(4.0);
                theme::text(
                    ui,
                    // Translators: The title of the panel Color… opens.
                    // {name} is the folder or playlist.
                    gettext(locale, "Color of {name}").replace("{name}", &open.name),
                    theme::bold(15.0),
                    palette.text,
                );
                ui.add_space(6.0);
                let mut picked = chosen.unwrap_or(colour);
                if colour_square(ui, &palette, locale, &mut picked) {
                    chosen = Some(picked);
                }
                ui.add_space(6.0);
                // The hex field keeps what is typed until it reads as a
                // colour.
                ui.horizontal_wrapped(|ui| {
                    // Translators: Beside the color's hexadecimal code,
                    // such as #E85AB4, in the panel Color… opens.
                    let label = pgettext(locale, "color", "Hex");
                    let label =
                        theme::text(ui, label.as_ref(), theme::regular(12.5), palette.secondary);
                    let id = panel_id().with("hex");
                    let shown = hex(chosen.unwrap_or(colour));
                    let mut text = ui
                        .data(|data| data.get_temp::<String>(id))
                        .unwrap_or_else(|| shown.clone());
                    let field = ui
                        .add(
                            egui::TextEdit::singleline(&mut text)
                                .desired_width(76.0)
                                .font(theme::regular(13.0)),
                        )
                        .labelled_by(label.id);
                    if field.changed()
                        && let Some(typed) = parse_colour(&text)
                    {
                        chosen = Some(typed);
                    }
                    if field.has_focus() {
                        ui.data_mut(|data| data.insert_temp(id, text));
                    } else {
                        ui.data_mut(|data| data.remove::<String>(id));
                    }
                    if theme::soft_button(ui, &palette, None, &gettext(locale, "Copy"), false)
                        .clicked()
                    {
                        ui.ctx().copy_text(shown);
                    }
                    if theme::soft_button(ui, &palette, None, &gettext(locale, "Paste"), false)
                        .clicked()
                    {
                        ui.data_mut(|data| data.insert_temp(paste_id, now));
                        ui.ctx()
                            .send_viewport_cmd(egui::ViewportCommand::RequestPaste);
                    }
                });
                if !app.settings.recent_colours.is_empty() {
                    ui.add_space(8.0);
                    // Translators: Over the colors last chosen with Color….
                    theme::text(
                        ui,
                        pgettext(locale, "colors", "Recent").as_ref(),
                        theme::regular(12.5),
                        palette.secondary,
                    );
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing.x = 4.0;
                        for kept in &app.settings.recent_colours {
                            let Some(recent) = theme::parse_hex(kept) else {
                                continue;
                            };
                            let current = chosen.unwrap_or(colour);
                            // Translators: A color last chosen with
                            // Color…, for screen readers. {color} is its
                            // code, such as #E85AB4.
                            let label =
                                gettext(locale, "Recent color {color}").replace("{color}", kept);
                            if swatch(
                                ui,
                                &palette,
                                recent.to_opaque(),
                                recent.to_opaque() == current,
                                &label,
                            )
                            .clicked()
                            {
                                chosen = Some(recent.to_opaque());
                            }
                        }
                    });
                }
                ui.add_space(10.0);
                ui.horizontal_wrapped(|ui| {
                    // Translators: In the panel Color… opens: drops the
                    // color chosen, so the folder or playlist takes the
                    // one the map gives it again.
                    if theme::pill_button(
                        ui,
                        &palette,
                        &gettext(locale, "Back to automatic"),
                        false,
                    )
                    .clicked()
                    {
                        automatic = true;
                    }
                    if theme::pill_button(ui, &palette, &gettext(locale, "Done"), true).clicked() {
                        done = true;
                    }
                });
            });
        });
    let (viewport, frame) = (ctx.viewport_id(), ctx.cumulative_frame_nr());
    ctx.data_mut(|data| data.insert_temp(drawn_id(), (viewport, frame)));
    if let Some(picked) = chosen
        && own != Some(picked)
    {
        app.actions.push(Action::SetItemColour {
            key: open.key.clone(),
            colour: hex(picked),
        });
    }
    if automatic {
        app.actions.push(Action::ClearItemColour(open.key.clone()));
        close(app, ctx, None);
        return;
    }
    let rect = area.response.rect;
    let outside = ctx.cumulative_frame_nr() != open.frame
        && ctx.input(|input| {
            input.pointer.any_pressed()
                && input
                    .pointer
                    .interact_pos()
                    .is_some_and(|pos| !rect.contains(pos))
        });
    if done || outside || ctx.input(|input| input.key_pressed(egui::Key::Escape)) {
        close(app, ctx, chosen.or(own));
    }
}

#[cfg(test)]
mod tests {
    use super::parse_colour;
    use egui::Color32;

    /// A color typed or pasted reads as `#RGB`, `#RRGGBB` or `#RRGGBBAA`,
    /// with or without the `#`, its alpha let go; nothing else does.
    #[test]
    fn colours_read_short_long_and_with_alpha_let_go() {
        let pink = Color32::from_rgb(0xE8, 0x5A, 0xB4);
        assert_eq!(parse_colour("#E85AB4"), Some(pink));
        assert_eq!(parse_colour(" e85ab4 "), Some(pink));
        assert_eq!(parse_colour("#E85AB400"), Some(pink), "alpha let go");
        assert_eq!(parse_colour("e85ab480"), Some(pink));
        let short = Color32::from_rgb(0xEE, 0x88, 0x55);
        assert_eq!(parse_colour("#e85"), Some(short));
        assert_eq!(parse_colour("E85"), Some(short));
        for bad in [
            "",
            "#",
            "#E8",
            "#E85A",
            "#E85AB",
            "#E85AB4A",
            "##E85",
            "#GGG",
            "#E85AB4801",
        ] {
            assert_eq!(parse_colour(bad), None, "{bad}");
        }
    }
}
