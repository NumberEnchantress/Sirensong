//! Color…: a folder's or a playlist's colour of its own, chosen in a small
//! panel beside it, for the map and the Library to draw it in (round 170).
//! What lies inside a folder with a colour of its own follows it in shades,
//! unless it has its own too.
//!
//! Paint mode (round 172): a brush over the Library gives a color to
//! press folders and playlists with, several one after another, from a
//! bar along the pane's foot.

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
    /// Set when it chooses the paint color of a Library pane rather than
    /// an item's own: whether that pane is pane 1, the middle.
    pub(crate) paint: Option<bool>,
    /// Set when it colors several at once, from the Colors page (round
    /// 173): the key of each; `key` is then empty.
    pub(crate) keys: Vec<String>,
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
        let own = current(app, &open);
        close(app, ctx, &open, own);
    }
}

/// The color the panel shows as chosen: the item's own, or the paint
/// color it chooses.
fn current(app: &App, open: &Open) -> Option<Color32> {
    match open.paint {
        Some(middle) => app
            .paint_in(middle)
            .and_then(|paint| paint.colour.as_deref())
            .and_then(parse_colour),
        None if !open.keys.is_empty() => {
            // Their own color while they all have the same.
            let mut own = open
                .keys
                .iter()
                .map(|key| super::playlist_map::own_colour(&app.settings, key));
            let first = own.next().flatten();
            own.all(|colour| colour == first).then_some(first).flatten()
        }
        None => super::playlist_map::own_colour(&app.settings, &open.key),
    }
}

/// Closes the panel if it chooses the paint color of the pane `middle`
/// says, as paint mode there ends.
pub(crate) fn close_paint_panel(ctx: &egui::Context, middle: bool) {
    if open_now(ctx).is_some_and(|open| open.paint == Some(middle)) {
        forget(ctx);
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
        paint: None,
        keys: Vec::new(),
    };
    show_open(ctx, open);
}

/// Opens the panel for the folders and playlists kept under `keys`, titled
/// `title`, beside `anchor`: Color selected… on the Colors page. What it
/// chooses goes to them all, one step for Undo while it stays open.
pub(crate) fn open_several(
    app: &mut App,
    ctx: &egui::Context,
    keys: Vec<String>,
    title: String,
    anchor: Rect,
) {
    close_if_open(app, ctx);
    let open = Open {
        key: String::new(),
        name: title,
        anchor,
        automatic: None,
        frame: ctx.cumulative_frame_nr(),
        paint: None,
        keys,
    };
    show_open(ctx, open);
}

/// Opens the panel for the paint color of the Library pane `middle` says,
/// beside `anchor`, More colors… on its bar.
pub(crate) fn open_for_paint(app: &mut App, ctx: &egui::Context, middle: bool, anchor: Rect) {
    close_if_open(app, ctx);
    let open = Open {
        key: String::new(),
        // Translators: The title of the panel More colors… opens in paint
        // mode, which chooses the color presses give.
        name: gettext(app.locale, "Paint color").into_owned(),
        anchor,
        automatic: None,
        frame: ctx.cumulative_frame_nr(),
        paint: Some(middle),
        keys: Vec::new(),
    };
    show_open(ctx, open);
}

fn show_open(ctx: &egui::Context, open: Open) {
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
/// the recent ones. A paint color goes among them once it paints something;
/// it goes on the paint bar as the panel closes, so the colors passed on
/// the way to it while dragging or typing don't fill the bar.
fn close(app: &mut App, ctx: &egui::Context, open: &Open, chosen: Option<Color32>) {
    match (chosen, open.paint) {
        (Some(colour), None) => app.actions.push(Action::RememberColour(hex(colour))),
        (Some(colour), Some(middle)) => app.actions.push(Action::KeepPaintColour {
            middle,
            colour: hex(colour),
        }),
        (None, _) => {}
    }
    forget(ctx);
}

fn forget(ctx: &egui::Context) {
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
    // Coloring several at once is for what is ticked on the Colors page,
    // so it closes once the page is left.
    if !open.keys.is_empty() && !super::colours::page_drawn(ctx) {
        forget(ctx);
        return;
    }
    let palette = app.palette;
    let locale = app.locale;
    let own = current(app, &open);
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
                let title = if open.paint.is_some() || !open.keys.is_empty() {
                    open.name.clone()
                } else {
                    // Translators: The title of the panel Color… opens.
                    // {name} is the folder or playlist.
                    gettext(locale, "Color of {name}").replace("{name}", &open.name)
                };
                theme::text(ui, title, theme::bold(15.0), palette.text);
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
        app.actions.push(match open.paint {
            Some(middle) => Action::SetPaintColour {
                middle,
                colour: Some(hex(picked)),
            },
            None if !open.keys.is_empty() => Action::SetColours {
                keys: open.keys.clone(),
                colour: Some(hex(picked)),
                token: Some(open.frame),
            },
            None => Action::SetItemColour {
                key: open.key.clone(),
                colour: hex(picked),
            },
        });
    }
    if automatic {
        app.actions.push(match open.paint {
            Some(middle) => Action::SetPaintColour {
                middle,
                colour: None,
            },
            None if !open.keys.is_empty() => Action::SetColours {
                keys: open.keys.clone(),
                colour: None,
                token: Some(open.frame),
            },
            None => Action::ClearItemColour(open.key.clone()),
        });
        close(app, ctx, &open, None);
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
        close(app, ctx, &open, chosen.or(own));
    }
}

/// The colors on the paint bar after the recent ones, until it has
/// [`PAINT_SWATCHES`].
const PAINTS: [&str; 9] = [
    "#E85AB4", "#FF5C8A", "#FFA94D", "#F2C14E", "#7BE495", "#1F7A8C", "#5BC0EB", "#B388FF",
    "#F2F2F2",
];

/// How many colors the paint bar offers.
const PAINT_SWATCHES: usize = 10;

/// Paint mode in one of the Library's panes (round 172): a press on a
/// folder or a playlist gives it the paint color, and a press on one that
/// has it already gives it back its automatic color. Kept while the app
/// runs only: it starts off.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Paint {
    /// The color a press gives, as `#RRGGBB`; none gives the automatic
    /// color back.
    pub(crate) colour: Option<String>,
    /// The colors on the bar, the recent ones first. They stay put while
    /// paint mode is on, so a color going first among the recent ones as it
    /// paints does not move them under the pointer.
    pub(crate) swatches: Vec<String>,
    /// What was given a color since paint mode came on, and the color,
    /// for its count of those that still have it.
    pub(crate) painted: std::collections::BTreeMap<String, String>,
}

impl Paint {
    /// Paint mode as it comes on: the recent colors and then the fixed
    /// ones to choose from, the first chosen.
    pub(crate) fn new(recent: &[String]) -> Self {
        let mut swatches: Vec<String> = Vec::new();
        for colour in recent.iter().map(String::as_str).chain(PAINTS) {
            if swatches.len() == PAINT_SWATCHES {
                break;
            }
            if let Some(colour) = parse_colour(colour).map(hex)
                && !swatches.contains(&colour)
            {
                swatches.push(colour);
            }
        }
        Self {
            colour: swatches.first().cloned(),
            swatches,
            painted: std::collections::BTreeMap::new(),
        }
    }

    /// Chooses the color presses give. More colors… chooses each color
    /// it passes on the way, and puts the last on the bar with
    /// [`Paint::keep`] as it closes.
    pub(crate) fn choose(&mut self, colour: Option<String>) {
        self.colour = colour;
    }

    /// Puts `colour`, chosen with More colors…, first on the bar, unless it
    /// is there already.
    pub(crate) fn keep(&mut self, colour: String) {
        if !self.swatches.contains(&colour) {
            self.swatches.insert(0, colour);
            self.swatches.truncate(PAINT_SWATCHES);
        }
    }

    /// How many folders and playlists were given a color since paint mode
    /// came on and have it still, by `colours`, the settings' own colors.
    pub(crate) fn painted_count(
        &self,
        colours: &std::collections::BTreeMap<String, String>,
    ) -> usize {
        self.painted
            .iter()
            .filter(|(key, colour)| colours.get(*key) == Some(*colour))
            .count()
    }
}

/// The settings key of what a Library row stands for, where a press in
/// paint mode can give it a color: a folder's, or a playlist's URI.
pub(crate) fn paint_key(folder: Option<&str>, uri: &str) -> Option<String> {
    match folder {
        Some(id) if !id.is_empty() => Some(folder_key(id)),
        Some(_) => None,
        None => takes_colour(uri).then(|| uri.to_string()),
    }
}

/// What a press on something `key` paints shows while the pointer is on
/// it, in paint mode: a hand, and a word.
pub(crate) fn paint_hover(app: &App, response: &egui::Response) {
    if response.hovered() {
        response.ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
        // Translators: Hover text on a folder or a playlist in paint mode:
        // a press gives it the color chosen on the paint bar.
        let hint = pgettext(app.locale, "press to paint", "Paint");
        response.clone().on_hover_text(hint.as_ref());
    }
}

/// The brush over the Library: paint mode in this pane, on or off. Not on
/// a phone, whose Library has no room for its bar.
pub(crate) fn brush_button(app: &mut App, ui: &mut egui::Ui, size: f32) {
    let palette = app.palette;
    let middle = app.drawing_middle_library();
    let on = app.paint_in(middle).is_some();
    // Translators: Button over the Library: paint mode, where a color is
    // chosen and then folders and playlists are pressed to give it to
    // them, several one after another.
    let label = gettext(app.locale, "Paint colors");
    let response = theme::icon_button(
        ui,
        Icon::Brush,
        size,
        if on {
            palette.accent
        } else {
            palette.secondary
        },
        if on {
            palette.accent_hover
        } else {
            palette.text
        },
        &label,
    );
    if response.clicked() {
        app.actions.push(Action::SetPaint { middle, on: !on });
    }
}

/// The most of a pane `height` tall that paint mode's bar may take.
pub(crate) fn bar_room(height: f32) -> f32 {
    (height - 96.0).max(height / 2.0).max(48.0)
}

/// The paint bar along the foot of the Library pane being drawn, while it
/// paints: the colors, the chosen one's code, More colors…, Automatic, how
/// many were painted, and Done. Gives back the room left above it, where
/// the pane draws its rows or map: all of what is left when it isn't
/// painting.
///
/// The bar gets a row of its own, as tall as it needs while 96 points stay
/// for the rows (and at least half the pane is its to take); what doesn't
/// fit scrolls. (Before round 174 it shortened the pane with
/// `set_max_height`, which in egui also puts the cursor back at the top:
/// the rows and the map were then drawn from the top of the pane, over its
/// own buttons, and ran down into the bar.)
pub(crate) fn paint_bar(app: &mut App, ui: &mut egui::Ui) -> Rect {
    let room = ui.available_rect_before_wrap();
    let middle = app.drawing_middle_library();
    let Some(paint) = app.paint_in(middle).cloned() else {
        return room;
    };
    let palette = app.palette;
    let locale = app.locale;
    let id = egui::Id::new(("paint-bar", middle));
    // Laid out at the height it took last time; its rows wrap in a narrow
    // pane, and scroll past half of it.
    let most = bar_room(room.height());
    let height = ui
        .data(|data| data.get_temp::<f32>(id))
        .unwrap_or(48.0)
        .min(most);
    let bar = Rect::from_min_max(
        egui::pos2(room.left(), (room.bottom() - height).max(room.top())),
        room.max,
    );
    let mut child = ui.new_child(
        egui::UiBuilder::new()
            .id_salt(id)
            .max_rect(bar)
            .layout(egui::Layout::top_down(egui::Align::Min)),
    );
    let current = paint.colour.as_deref().and_then(parse_colour);
    // How tall its rows are, scrolled or not: the bar is measured by them,
    // not by the room it had this time.
    let content = egui::Frame::new()
        .fill(palette.surface)
        .stroke(Stroke::new(1.0, palette.outline))
        .corner_radius(CornerRadius::same(10))
        .inner_margin(egui::Margin::symmetric(10, 6))
        .show(&mut child, |ui| {
            ui.set_width(ui.available_width());
            egui::ScrollArea::vertical()
                .id_salt(("paint-bar-rows", middle))
                .max_height((most - 12.0).max(24.0))
                .auto_shrink([false, true])
                .show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = vec2(4.0, 6.0);
                // Translators: The name on the bar of paint mode, before its
                // colors.
                let title = pgettext(locale, "paint mode", "Paint");
                theme::text(ui, title.as_ref(), theme::bold(14.0), palette.accent);
                ui.add_space(4.0);
                for kept in &paint.swatches {
                    let Some(colour) = parse_colour(kept) else {
                        continue;
                    };
                    // Translators: For screen readers: a color on the bar of
                    // paint mode. {color} is its code, such as #E85AB4.
                    let label = gettext(locale, "Paint color {color}").replace("{color}", kept);
                    if swatch(ui, &palette, colour, current == Some(colour), &label).clicked() {
                        app.actions.push(Action::SetPaintColour {
                            middle,
                            colour: Some(kept.clone()),
                        });
                    }
                }
                ui.add_space(6.0);
                if let Some(code) = &paint.colour {
                    theme::text(ui, code.as_str(), theme::semibold(12.5), palette.text);
                    ui.add_space(4.0);
                }
                // Translators: On the bar of paint mode: opens the color
                // panel to choose the color presses give.
                let more = gettext(locale, "More colors…");
                let response = theme::soft_button(ui, &palette, None, &more, false);
                if response.clicked() {
                    open_for_paint(app, ui.ctx(), middle, response.rect);
                }
                // Translators: On the bar of paint mode: presses give
                // folders and playlists back the color the map gives them.
                let automatic = pgettext(locale, "color", "Automatic");
                if theme::soft_button(ui, &palette, None, &automatic, paint.colour.is_none())
                    .clicked()
                {
                    app.actions.push(Action::SetPaintColour {
                        middle,
                        colour: None,
                    });
                }
                let painted = paint.painted_count(&app.settings.item_colours);
                if painted > 0 {
                    ui.add_space(4.0);
                    // Translators: On the bar of paint mode: how many folders
                    // and playlists were painted since it came on.
                    let count = gettext(locale, "Painted: {count}")
                        .replace("{count}", &painted.to_string());
                    theme::text(ui, count, theme::regular(12.5), palette.secondary);
                }
                ui.add_space(4.0);
                if theme::pill_button(ui, &palette, &gettext(locale, "Done"), true).clicked() {
                    app.actions.push(Action::SetPaint { middle, on: false });
                }
            });
                })
                .content_size
                .y
        })
        .inner;
    // The frame's margins (6 above and below) and its line.
    let used = (content + 14.0).min(most);
    if (used - height).abs() > 0.5 {
        ui.data_mut(|data| data.insert_temp(id, used));
        ui.ctx().request_repaint();
    }
    let above = Rect::from_min_max(room.min, egui::pos2(room.right(), (bar.top() - 6.0).max(room.top())));
    ui.data_mut(|data| data.insert_temp(egui::Id::new(("paint-bar-rect", middle)), bar));
    above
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
