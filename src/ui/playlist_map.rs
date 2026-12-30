//! Home as a map of the Library, as the sidebar lists it: the kinds its
//! filters tick, in its order, each folder holding what it holds. Drawn as
//! a round tree, each level of folders a ring further from the root, or as
//! circles, each folder around everything it holds. An open folder is the
//! root. Nodes stay small until the pointer comes, when one grows and its
//! neighbours step aside; everything eases to where it belongs, grows in
//! as it comes and shrinks away as it goes.

use std::collections::{HashMap, HashSet};
use std::f32::consts::{PI, TAU};

use egui::{Color32, Pos2, Rect, Sense, Stroke, Vec2, vec2};

use crate::app::App;
use crate::i18n::gettext;
use crate::model::{Action, DragTrack, Page};
use crate::settings::{LibraryShelf, MapFocus, MapLayout};
use crate::theme::{self, Icon};

/// The space kept between neighbours, a grown node's too.
const GAP: f32 = 8.0;
/// How much of a folder's picture shows in its circle in Circles, under
/// what it holds (round 182).
const PICTURE_IN_CIRCLE: f32 = 0.45;
/// The least radius a hovered node grows to on screen.
const GROWN: f32 = 26.0;
/// The band a folder's circle keeps at its top for its name.
const NAME_BAND: f32 = 16.0;

/// Where everything on the map is drawn and where the view looks, kept
/// between frames and visits to Home.
#[derive(Default)]
pub struct MapState {
    drawn: HashMap<String, Drawn>,
    camera: Camera,
    /// The layout last worked out, and what it was worked out from.
    cache: Option<(u64, Vec<Place>)>,
    /// In the tree, the branches of the layout last worked out that hold
    /// what lies loose, with no node of their own.
    spokes: Vec<Spoke>,
    /// In the relation graph, the related pairs of the layout last worked
    /// out, by their place in its nodes, with their strength from 0 to 1.
    edges: Vec<(usize, usize, f32)>,
    /// The boxes behind what lies loose last drawn, each with its parent
    /// and the wedges of the folders beside it, on screen round the root.
    #[cfg(test)]
    pub(crate) boxes: Vec<(usize, Wedge, Vec<Wedge>)>,
    /// The folder whose slice was last lit as where a drop would go.
    #[cfg(test)]
    pub(crate) lit_slice: Option<String>,
    hovered: Option<String>,
    /// What the view was last fitted to, to fit it again when that changes.
    fitted: Option<u64>,
    /// A double-click fits the view to everything, and another to the
    /// focus again.
    whole: bool,
    /// The playlist or folder being dragged to a new place, by its key.
    moving: Option<String>,
    /// A folder's band clicked, and when: opened once it is clear the
    /// click was not the first of a double-click.
    band_click: Option<(f64, String)>,
    /// The folder whose band was right-clicked (or long-pressed), while
    /// its menu is open: the menu its node has.
    band_menu: Option<String>,
}

/// How long after a click on a folder's band a second makes it a
/// double-click, in seconds, as egui counts it.
const DOUBLE_CLICK: f64 = 0.3;

/// A folder's part of the map on screen, to find what a click on it means:
/// the ring round `hub` from `inner` to `outer` across the angles `from`
/// to `to`, in radians clockwise from the right.
struct Band {
    folder: String,
    hub: Pos2,
    inner: f32,
    outer: f32,
    from: f32,
    to: f32,
}

impl Band {
    fn contains(&self, at: Pos2) -> bool {
        let off = at - self.hub;
        let distance = off.length();
        if distance < self.inner || distance > self.outer {
            return false;
        }
        self.to - self.from >= TAU
            || (off.y.atan2(off.x) - self.from).rem_euclid(TAU) <= self.to - self.from
    }
}

/// A filled ring round `hub` from `inner` to `outer`, across the angles
/// `from` to `to`.
fn band_shape(hub: Pos2, inner: f32, outer: f32, from: f32, to: f32, colour: Color32) -> egui::Shape {
    let steps = ((to - from).abs() * outer / 6.0).ceil().clamp(2.0, 128.0) as u32;
    let mut mesh = egui::Mesh::default();
    for step in 0..=steps {
        let angle = from + (to - from) * step as f32 / steps as f32;
        let towards = vec2(angle.cos(), angle.sin());
        mesh.colored_vertex(hub + towards * inner, colour);
        mesh.colored_vertex(hub + towards * outer, colour);
        if step > 0 {
            let at = 2 * step;
            mesh.add_triangle(at - 2, at - 1, at);
            mesh.add_triangle(at - 1, at + 1, at);
        }
    }
    egui::Shape::mesh(mesh)
}

#[cfg(all(test, feature = "demo"))]
impl MapState {
    /// Whether the map still draws `key`, here or shrinking away.
    pub(crate) fn draws(&self, key: &str) -> bool {
        self.drawn.contains_key(key)
    }

    /// Whether a playlist or folder is being dragged on it.
    pub(crate) fn moving(&self) -> bool {
        self.moving.is_some()
    }

    /// The folder whose slice was lit last frame as where a drop goes.
    #[cfg(test)]
    pub(crate) fn lit_slice(&self) -> Option<&str> {
        self.lit_slice.as_deref()
    }
}

/// Where a node sits and how large it is, in the map's own units.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Place {
    pub(crate) at: Vec2,
    pub(crate) radius: f32,
    /// In the tree, where a folder's branch turns round its ring, as a
    /// share of its distance from the root.
    pub(crate) elbow: f32,
}

/// A node as drawn, with what it is now or, gone, was last.
type Shown<'a> = (&'a Drawn, &'a Node);

/// A node as drawn: easing toward its place, and fading in or out.
struct Drawn {
    at: Vec2,
    radius: f32,
    /// How present it is: 0 coming or gone, 1 here.
    shown: f32,
    /// Still in the Library; one that left shrinks into its parent.
    here: bool,
    elbow: f32,
    node: Node,
    parent: Option<String>,
}

/// The view: where the map's origin is from the middle of the map, how
/// large a unit is, and how far the map is turned, in radians clockwise on
/// screen. `auto` follows the fit until the view is moved by hand.
#[derive(Default)]
struct Camera {
    pan: Vec2,
    zoom: f32,
    turn: f32,
    /// The wheel last moved with Shift or Ctrl held: egui spreads a wheel's
    /// scroll over the next frames, and that tail turned, so must not zoom.
    turning: bool,
    /// The wheel's turn still to come, in radians: each notch eases in
    /// over a few frames rather than jumping.
    owed: f32,
    /// What the owed turn turns about, from the middle of the map.
    pivot: Vec2,
    auto: bool,
}

/// How far a point of wheel scrolling turns the map, in radians: a notch
/// of a mouse wheel turns it about ten degrees.
const TURN_PER_POINT: f32 = 0.0035;

/// How far the turn indicator sits in from a picker map's bottom-right
/// corner, which has no bar to hold it.
const TURN_ICON_INSET: f32 = 8.0;

/// The turn indicator's size: that of an icon button on the map's bar.
fn turn_indicator_size(ui: &egui::Ui) -> Vec2 {
    let edge = theme::soft_icon_button_width(ui);
    vec2(edge, edge - 8.0)
}

/// What the map turns about now, shown at `rect` as a chip like the bar's
/// own buttons, so the Alt choice shows without trying it: a dot in a
/// circle for the centre node, a pointer for the pointer. Its name is its
/// tooltip and what screen readers say.
fn turn_indicator(
    ui: &mut egui::Ui,
    palette: &theme::Palette,
    locale: crate::i18n::Locale,
    rect: Rect,
    id: egui::Id,
    about_pointer: bool,
) {
    let note = if about_pointer {
        // Translators: A small mark on the playlist map's bar of view choices: turning the map now turns about the mouse pointer.
        gettext(locale, "Turns about the pointer")
    } else {
        // Translators: A small mark on the playlist map's bar of view choices: turning the map now turns about the node at its centre.
        gettext(locale, "Turns about the center")
    };
    let response = ui.interact(rect, id, Sense::hover());
    if ui.is_rect_visible(rect) {
        let fill = if response.hovered() {
            palette.surface_hover
        } else {
            palette.surface
        };
        let painter = ui.painter();
        painter.rect_filled(rect, rect.height() / 2.0, fill);
        paint_pivot_icon(
            painter,
            Rect::from_center_size(rect.center(), Vec2::splat(15.0)),
            about_pointer,
            palette.text,
        );
    }
    {
        let note = note.clone();
        response.widget_info(move || {
            egui::WidgetInfo::labeled(egui::WidgetType::Label, true, note.clone())
        });
    }
    response.on_hover_text(note);
}

/// The turn icon in `rect`: a dot in a circle while the map turns about
/// its centre node, an arrow pointer while it turns about the pointer.
fn paint_pivot_icon(painter: &egui::Painter, rect: Rect, about_pointer: bool, colour: Color32) {
    let stroke = Stroke::new(1.5, colour);
    if about_pointer {
        // An arrow pointer, its tip at the top left, in outline.
        let scale = rect.height() / 14.0;
        let origin = rect.center() - vec2(4.5, 7.0) * scale;
        let points = [
            (0.0, 0.0),
            (0.0, 11.0),
            (3.0, 8.4),
            (5.4, 13.2),
            (7.2, 12.4),
            (4.8, 7.6),
            (8.6, 7.6),
        ]
        .into_iter()
        .map(|(x, y)| origin + vec2(x, y) * scale)
        .collect();
        painter.add(egui::Shape::closed_line(points, stroke));
    } else {
        painter.circle_stroke(rect.center(), rect.height() * 0.36, stroke);
        painter.circle_filled(rect.center(), rect.height() * 0.12, colour);
    }
}

/// How quickly an owed turn eases in, per second.
const TURN_EASE: f32 = 16.0;

/// Turn the view by `angle` radians about `pivot`, a point from the middle
/// of the map, keeping that point where it is on screen.
fn turn_about(camera: &mut Camera, pivot: Vec2, angle: f32) {
    let spin = egui::emath::Rot2::from_angle(angle);
    camera.pan = pivot + spin * (camera.pan - pivot);
    camera.turn = (camera.turn + angle).rem_euclid(TAU);
    camera.auto = false;
}

/// Whether the wheel turns the map with these keys held: Shift, or Ctrl
/// (Command on a Mac). Alt alone leaves the wheel zooming.
fn turns_with(modifiers: egui::Modifiers) -> bool {
    modifiers.shift || modifiers.ctrl || modifiers.command
}

/// How far the wheel turned the map this frame, in points, clockwise on
/// screen: with Shift held, scrolling down turns it clockwise and up
/// counter-clockwise; with Ctrl, the other way round; and both the other
/// way again with `reversed`. Read from the wheel's own events, before egui
/// makes Ctrl's wheel a zoom and Shift's a sideways scroll; a wheel the
/// system has already turned sideways counts the same.
fn turning_scroll(input: &egui::InputState, line: f32, page: f32, reversed: bool) -> f32 {
    input
        .events
        .iter()
        .filter_map(|event| match event {
            egui::Event::MouseWheel {
                unit,
                delta,
                modifiers,
                ..
            } if turns_with(*modifiers) => {
                let scale = match unit {
                    egui::MouseWheelUnit::Point => 1.0,
                    egui::MouseWheelUnit::Line => line,
                    egui::MouseWheelUnit::Page => page,
                };
                // egui's wheel is positive scrolled up; Shift's down is
                // clockwise.
                let shift_way = f32::from(u8::from(modifiers.shift))
                    - f32::from(u8::from(modifiers.ctrl || modifiers.command));
                let way = if reversed { -shift_way } else { shift_way };
                Some(-(delta.y + delta.x) * scale * way)
            }
            _ => None,
        })
        .sum()
}

/// A trackpad's pinch this frame, without the wheel zoom egui adds to it
/// while Ctrl is held: that wheel turns the map.
fn pinch_only(input: &egui::InputState) -> f32 {
    input
        .events
        .iter()
        .filter_map(|event| match event {
            egui::Event::Zoom(factor) => Some(*factor),
            _ => None,
        })
        .product()
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Kind {
    Library,
    Folder(String),
    /// A kind's own branch, while the map holds more than one.
    Group(LibraryShelf),
    /// Anything that opens a page: Liked Songs, Local Files, a playlist,
    /// album, artist or podcast.
    Item(Page),
}

#[derive(Clone, Debug)]
pub(crate) struct Node {
    pub(crate) key: String,
    pub(crate) kind: Kind,
    pub(crate) name: String,
    image: Option<String>,
    round: bool,
    songs: Option<u32>,
    takes_songs: bool,
    pub(crate) parent: Option<usize>,
    pub(crate) children: Vec<usize>,
    /// Steps from the root.
    pub(crate) depth: usize,
    /// Inside what the map is about: the open folder, and what the
    /// Library's filters list.
    pub(crate) focus: bool,
    /// Outside the open folder: the way back out, kept out of view.
    pub(crate) away: bool,
    pub(crate) radius: f32,
    /// The Library's own row, for its right-click menu.
    pub(crate) entry: Option<super::sidebar::Entry>,
    /// Time listened to it, a folder's what it holds, in milliseconds,
    /// while the map is sized by listening.
    pub(crate) listened: Option<u64>,
    /// The Library's search finds it: marked, and named.
    pub(crate) matched: bool,
    /// Its colour, from the folder it is in.
    pub(crate) tint: Tint,
}

/// Where something on the map falls in the rainbow of the folder its
/// colours start from.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) enum Tint {
    /// Outside the folder the colours start from: drawn as before.
    #[default]
    Plain,
    /// Loose in the folder the colours start from, in no folder of its
    /// own: white on a dark theme, black on a light one.
    Loose,
    /// In a folder's share of the rainbow, at this hue, from 0 for red;
    /// `level` folders down from where the colours start, from 1; and
    /// whether it is an odd one of the folders beside it, drawn a shade
    /// darker to stand apart from its neighbours.
    Band { hue: f32, level: u8, odd: bool },
    /// A colour chosen for it with Color…, or for a folder it is in:
    /// `shade` folders down from the one it was chosen for, from 0 for the
    /// colour itself; whether it is an odd one of the folders beside it,
    /// drawn a shade apart; and whether it lies loose where the colours
    /// start.
    Own {
        colour: Color32,
        shade: u8,
        odd: bool,
        loose: bool,
    },
}

impl Tint {
    /// Lies loose where the colours start, in no folder: gathered in the
    /// box behind what lies loose, whatever its own colour.
    pub(crate) fn loose(self) -> bool {
        matches!(self, Self::Loose | Self::Own { loose: true, .. })
    }
}

/// The part of the colour wheel the rainbow takes: all of it, so the
/// first folders' colours are as far apart as they can be.
const RAINBOW: f32 = 1.0;

/// What a row is to the colours.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Role {
    /// Anything that opens a page.
    Item,
    /// A folder: it takes a share of the rainbow.
    Folder,
    /// A kind's own branch: it takes no share, and what it holds shares
    /// out the part of the rainbow the branch is in, as though nothing
    /// else were there.
    Branch,
    /// The branch of a kind the Library does not list: left plain, with
    /// all it holds.
    Aside,
}

/// The tint of each row, for rows in tree order, each held by the last
/// row before it one `depth` higher that holds others; coloured from the
/// row `base`, or from the top. Each folder where the colours start, and
/// one more share for what lies loose there, takes an even share of the
/// rainbow, and each folder's share is shared out again among the folders
/// in it, and so on down. What lies loose in a folder takes the folder's
/// own colour.
#[cfg(test)]
pub(crate) fn tints(rows: &[(u8, Role)], base: Option<usize>) -> Vec<Tint> {
    tints_with(rows, base, &[])
}

/// The tints of `tints`, where a row with a colour of its own in `own`, by
/// its place among the rows, takes that colour instead of its share of the
/// rainbow, and keeps its place in it, so the folders beside it keep theirs.
/// The folders inside it take shades of it, and what lies loose in it the
/// colour itself, unless they have their own.
pub(crate) fn tints_with(
    rows: &[(u8, Role)],
    base: Option<usize>,
    own: &[Option<Color32>],
) -> Vec<Tint> {
    let own_at = |index: usize| own.get(index).copied().flatten();
    let mut tints = vec![Tint::Plain; rows.len()];
    let mut children: Vec<Vec<usize>> = vec![Vec::new(); rows.len()];
    let mut top = Vec::new();
    let mut open: Vec<usize> = Vec::new();
    for (index, &(depth, role)) in rows.iter().enumerate() {
        while open.last().is_some_and(|&last| rows[last].0 >= depth) {
            open.pop();
        }
        match open.last() {
            Some(&parent) => children[parent].push(index),
            None => top.push(index),
        }
        if role != Role::Item {
            open.push(index);
        }
    }
    let first = match base {
        Some(base) => std::mem::take(&mut children[base]),
        None => top,
    };
    // Colours that start at a folder with a colour of its own start from
    // that colour, as they would below it were they to start higher up:
    // what lies loose in it takes the colour itself, still loose where the
    // colours start, and the folders in it shades of it.
    let start = base.and_then(own_at).map(|colour| Tint::Own {
        colour,
        shade: 0,
        odd: false,
        loose: true,
    });
    // What shares out a part of the rainbow: its members, the part, the
    // tint of the folder holding them, and the level they are at.
    type Share = (Vec<usize>, f32, f32, Option<Tint>, u8);
    let mut stack: Vec<Share> = vec![(first, 0.0, RAINBOW, start, 1)];
    while let Some((members, from, to, holder, level)) = stack.pop() {
        let mut folders = Vec::new();
        let mut loose = Vec::new();
        for member in members {
            match rows[member].1 {
                Role::Item => loose.push(member),
                Role::Folder => folders.push(member),
                Role::Branch => {
                    stack.push((std::mem::take(&mut children[member]), from, to, holder, level));
                }
                Role::Aside => {}
            }
        }
        for &item in &loose {
            tints[item] = match own_at(item) {
                Some(colour) => Tint::Own {
                    colour,
                    shade: 0,
                    odd: false,
                    loose: holder.is_none_or(Tint::loose),
                },
                None => holder.unwrap_or(Tint::Loose),
            };
        }
        let shares = folders.len() + usize::from(!loose.is_empty());
        let share = (to - from) / shares.max(1) as f32;
        for (slot, &folder) in folders.iter().enumerate() {
            let start = from + share * slot as f32;
            let odd = slot % 2 == 1;
            let tint = match (own_at(folder), holder) {
                (Some(colour), _) => Tint::Own {
                    colour,
                    shade: 0,
                    odd: false,
                    loose: false,
                },
                (None, Some(Tint::Own { colour, shade, .. })) => Tint::Own {
                    colour,
                    shade: shade.saturating_add(1),
                    odd,
                    loose: false,
                },
                (None, _) => Tint::Band {
                    hue: start + share / 2.0,
                    level,
                    odd,
                },
            };
            tints[folder] = tint;
            stack.push((
                std::mem::take(&mut children[folder]),
                start,
                start + share,
                Some(tint),
                level.saturating_add(1),
            ));
        }
    }
    tints
}

/// The colour a tint is drawn in, if any: the first folders in the
/// starkest colours there are, those deeper a little deeper in tone, and
/// every other one of those beside each other a shade darker still.
pub(crate) fn tint_colour(tint: Tint, palette: &theme::Palette) -> Option<Color32> {
    match tint {
        Tint::Plain => None,
        Tint::Loose => Some(if palette.dark {
            Color32::WHITE
        } else {
            Color32::BLACK
        }),
        Tint::Band { hue, level, odd } => {
            let deeper = f32::from(level.saturating_sub(1)).min(3.0);
            let top = if palette.dark { 1.0 } else { 0.85 };
            let shade = if odd && level > 1 { 0.16 } else { 0.0 };
            let value = top - 0.17 * deeper - shade;
            Some(egui::ecolor::Hsva::new(hue, 1.0 - 0.1 * deeper, value, 1.0).into())
        }
        Tint::Own {
            colour, shade: 0, ..
        } => Some(colour),
        Tint::Own {
            colour, shade, odd, ..
        } => Some(own_shade(colour, shade, odd, palette)),
    }
}

/// A shade of a colour chosen for a folder, for a folder `shade` down
/// inside it: a little darker each level, a little less strong, and a
/// shade more apart for every other one beside another; lighter instead
/// where darker would sink into a dark theme, so each still reads on it.
fn own_shade(colour: Color32, shade: u8, odd: bool, palette: &theme::Palette) -> Color32 {
    let mut hsva = egui::ecolor::Hsva::from(colour);
    let deeper = f32::from(shade).min(3.0);
    let step = 0.14 * deeper + if odd { 0.1 } else { 0.0 };
    let (floor, ceiling): (f32, f32) = if palette.dark { (0.4, 1.0) } else { (0.0, 0.8) };
    hsva.v = if hsva.v - step >= floor {
        hsva.v - step
    } else {
        (hsva.v + step).min(ceiling.max(hsva.v))
    };
    hsva.s *= 1.0 - 0.1 * deeper;
    hsva.a = 1.0;
    hsva.into()
}

/// The colour chosen for a folder or playlist with Color…, by its key:
/// `folder:` and the folder's id, or the playlist's URI.
pub(crate) fn own_colour(settings: &crate::settings::Settings, key: &str) -> Option<Color32> {
    settings
        .item_colours
        .get(key)
        .and_then(|colour| theme::parse_hex(colour))
        .map(Color32::to_opaque)
}

/// A folder's colour as it fills its part of the map: solid, so the
/// parts of folders inside it lie over it and do not mix with it, each
/// clearly its own.
fn swatch(palette: &theme::Palette, colour: Color32, presence: f32) -> Color32 {
    let strength = if palette.dark { 0.36 } else { 0.55 };
    palette.panel.lerp_to_gamma(colour, strength * presence)
}

/// What fills the box behind what lies in no folder: enough of `colour`
/// to stand apart from the map, and little enough to read names on.
fn box_fill(palette: &theme::Palette, colour: Color32, presence: f32) -> Color32 {
    palette.panel.lerp_to_gamma(colour, 0.22 * presence)
}

/// The edges of a ring round `hub` from `inner` out, across the angles
/// `from` to `to`: up its sides and along its inner edge, where it meets
/// what lies round it, and, `closed`, along its outer edge back to where
/// it began.
fn band_edges(hub: Pos2, inner: f32, outer: f32, from: f32, to: f32, closed: bool) -> Vec<Pos2> {
    let steps = |distance: f32| {
        ((to - from).abs() * distance / 6.0)
            .ceil()
            .clamp(1.0, 128.0) as u32
    };
    let at = |angle: f32, distance: f32| hub + vec2(angle.cos(), angle.sin()) * distance;
    let mut points = vec![at(from, outer)];
    let along = steps(inner);
    points
        .extend((0..=along).map(|step| at(from + (to - from) * step as f32 / along as f32, inner)));
    points.push(at(to, outer));
    if closed {
        let along = steps(outer);
        points.extend(
            (1..=along).map(|step| at(to + (from - to) * step as f32 / along as f32, outer)),
        );
    }
    points
}

/// Where a node's name goes, from the node's place on screen: outward,
/// away from its branch, or below it.
fn name_place(
    centre: Pos2,
    radius: f32,
    square: bool,
    outward: Option<Vec2>,
) -> (Pos2, egui::Align2) {
    // A square's side is further off towards its corners.
    let reach = |outward: Vec2| {
        let side = if square {
            radius / outward.x.abs().max(outward.y.abs()).max(0.5)
        } else {
            radius
        };
        side + 5.0
    };
    match outward {
        Some(outward) if outward.x >= 0.0 => {
            (centre + outward * reach(outward), egui::Align2::LEFT_CENTER)
        }
        Some(outward) => (
            centre + outward * reach(outward),
            egui::Align2::RIGHT_CENTER,
        ),
        None => (centre + vec2(0.0, radius + 4.0), egui::Align2::CENTER_TOP),
    }
}

/// Fills a node in the map's shape: a circle, or a square `radius` from
/// its centre to its sides with corners of `corner`.
fn node_fill(painter: &egui::Painter, centre: Pos2, radius: f32, corner: f32, colour: Color32) {
    if corner >= radius {
        painter.circle_filled(centre, radius, colour);
    } else {
        painter.rect_filled(
            Rect::from_center_size(centre, Vec2::splat(radius * 2.0)),
            corner,
            colour,
        );
    }
}

/// Outlines a node in the map's shape, `grow` outside it.
fn node_ring(
    painter: &egui::Painter,
    centre: Pos2,
    radius: f32,
    corner: f32,
    grow: f32,
    stroke: Stroke,
) {
    if corner >= radius {
        painter.circle_stroke(centre, radius + grow, stroke);
    } else {
        painter.rect_stroke(
            Rect::from_center_size(centre, Vec2::splat((radius + grow) * 2.0)),
            if corner > 0.0 { corner + grow } else { 0.0 },
            stroke,
            egui::StrokeKind::Middle,
        );
    }
}

/// How much further a folder's band reaches than the bands inside it,
/// and than the last thing in it, where bands end with what they hold.
const BAND_ROOM: f32 = 7.0;

/// The row where the map's colours start: the open folder's, unless they
/// start from the top of the Library.
fn colour_base(app: &App, rows: &[super::sidebar::MapRow]) -> Option<usize> {
    if app.settings.home.map_absolute_colours {
        return None;
    }
    let open = app.library_folder.as_deref()?;
    rows.iter().position(|row| row.folder.as_deref() == Some(open))
}

/// The tints of the map's rows, as `tints_with` gives them, with the
/// colours chosen for them.
fn row_tints(app: &App, rows: &[super::sidebar::MapRow]) -> Vec<Tint> {
    row_tints_but(app, rows, None)
}

/// The tints of the map's rows, as though the row with the key `but` had
/// no colour of its own.
fn row_tints_but(app: &App, rows: &[super::sidebar::MapRow], but: Option<&str>) -> Vec<Tint> {
    row_tints_from(app, rows, but, colour_base(app, rows))
}

/// The tints of the map's rows, as though the row with the key `but` had
/// no colour of its own, with the colours starting at the row `base`, or
/// from the top.
fn row_tints_from(
    app: &App,
    rows: &[super::sidebar::MapRow],
    but: Option<&str>,
    base: Option<usize>,
) -> Vec<Tint> {
    let own: Vec<Option<Color32>> = rows
        .iter()
        .map(|row| {
            (row.group.is_none() && Some(row.key.as_str()) != but)
                .then(|| own_colour(&app.settings, &row.key))
                .flatten()
        })
        .collect();
    let shape: Vec<(u8, Role)> = rows
        .iter()
        .map(|row| {
            let role = match (&row.page, &row.group) {
                (Some(_), _) => Role::Item,
                (None, Some(_)) if row.listed => Role::Branch,
                (None, Some(_)) => Role::Aside,
                (None, None) => Role::Folder,
            };
            (row.depth, role)
        })
        .collect();
    tints_with(&shape, base, &own)
}

/// Each folder's colour on the map, by its rootlist id, for the Library to
/// mark its folders the same; and each playlist's colour of its own, by its
/// URI.
pub(crate) fn folder_colours(app: &App) -> HashMap<String, Color32> {
    let rows = super::sidebar::map_rows(app);
    let tints = row_tints(app, &rows);
    rows.into_iter()
        .zip(tints)
        .filter_map(|(row, tint)| match row.folder {
            Some(id) => Some((id, tint_colour(tint, &app.palette)?)),
            None if row.page.is_some() => {
                let colour = own_colour(&app.settings, &row.key)?;
                Some((row.key, colour))
            }
            None => None,
        })
        .collect()
}

/// The colour each of the map's `rows` is drawn in with its colours
/// starting from the top of the Library, whatever folder is open: its own,
/// or the one the map gives it, its share of the rainbow or its folder's
/// (round 173, for the Colors page). `None` where it has none.
pub(crate) fn row_colours(app: &App, rows: &[super::sidebar::MapRow]) -> Vec<Option<Color32>> {
    row_tints_from(app, rows, None, None)
        .into_iter()
        .map(|tint| tint_colour(tint, &app.palette))
        .collect()
}

/// The colour the map would give the folder or playlist with the key `key`
/// had it no colour of its own: its share of the rainbow, or its folder's.
/// `None` where it has none, outside where the colours start.
pub(crate) fn automatic_colour(app: &App, key: &str) -> Option<Color32> {
    let rows = super::sidebar::map_rows(app);
    let tints = row_tints_but(app, &rows, Some(key));
    rows.iter()
        .zip(tints)
        .find(|(row, _)| row.key == key)
        .and_then(|(_, tint)| tint_colour(tint, &app.palette))
}

impl Node {
    fn holds(&self) -> bool {
        matches!(self.kind, Kind::Library | Kind::Folder(_) | Kind::Group(_))
    }

    /// Laid out and drawn as something that holds: anything with children,
    /// and a folder even while it is empty, so it still looks like one.
    fn container(&self) -> bool {
        !self.children.is_empty() || matches!(self.kind, Kind::Folder(_))
    }
}

/// The map's nodes, the root first and every node before what it holds:
/// the Library as the sidebar lists it, the open folder at the root. With
/// the folder's Only, the rest of the Library is left out; otherwise, in
/// the tree, the way back out hangs from the folder, behind what it holds,
/// and in circles the folder stays inside the rest. With the filters'
/// Only, what they leave out is left out; otherwise it stays, out of
/// focus.
pub(crate) fn graph(app: &App, side: bool) -> Vec<Node> {
    let home = app.settings.home;
    let rows = super::sidebar::map_rows(app);
    let mut raw: Vec<Node> = Vec::with_capacity(rows.len() + 1);
    raw.push(Node {
        key: "library".into(),
        kind: Kind::Library,
        name: gettext(app.locale, "Library").into_owned(),
        image: None,
        round: false,
        songs: None,
        takes_songs: false,
        parent: None,
        children: Vec::new(),
        depth: 0,
        focus: true,
        away: false,
        radius: 0.0,
        entry: None,
        listened: None,
        matched: false,
        tint: Tint::Plain,
    });
    let mut listed = vec![true];
    let mut keys: HashSet<String> = HashSet::from(["library".to_string()]);
    let mut open: Vec<(u8, usize)> = Vec::new();
    let tints = row_tints(app, &rows);
    for (row, tint) in rows.into_iter().zip(tints) {
        while open.last().is_some_and(|(depth, _)| *depth >= row.depth) {
            open.pop();
        }
        let parent = open.last().map_or(0, |(_, index)| *index);
        let index = raw.len();
        // Something met twice gets a key of its own each time.
        let key = if keys.contains(&row.key) {
            format!("{}#{index}", row.key)
        } else {
            row.key
        };
        keys.insert(key.clone());
        let kind = match (row.folder, row.group, row.page) {
            (Some(id), _, _) => Kind::Folder(id),
            (None, Some(shelf), _) => Kind::Group(shelf),
            (None, None, Some(page)) => Kind::Item(page),
            (None, None, None) => Kind::Folder(String::new()),
        };
        if matches!(kind, Kind::Folder(_) | Kind::Group(_)) {
            open.push((row.depth, index));
        }
        raw[parent].children.push(index);
        raw.push(Node {
            key,
            kind,
            name: row.name,
            image: row.image,
            round: row.round,
            songs: row.songs,
            takes_songs: row.takes_songs,
            parent: Some(parent),
            children: Vec::new(),
            depth: 0,
            focus: true,
            away: false,
            radius: 0.0,
            entry: row.entry,
            listened: None,
            matched: row.matched,
            tint,
        });
        listed.push(row.listed);
    }
    let count = raw.len();
    if home.map_listening {
        let times = app.plays.listening();
        for node in &mut raw {
            node.listened = Some(
                listening_key(&node.kind)
                    .and_then(|key| times.get(&key).copied())
                    .unwrap_or(0),
            );
        }
        // What a folder holds comes after it: from the end, each adds its
        // time to its folder's, as the Library holds them.
        for index in (1..count).rev() {
            let parent = raw[index].parent.unwrap_or(0);
            let time = raw[index].listened.unwrap_or(0);
            if let Some(held) = &mut raw[parent].listened {
                *held += time;
            }
        }
    }
    let parent_of = |index: usize| raw[index].parent.unwrap_or(0);
    // Every node comes after the one holding it, so one pass settles each.
    let mut keep = vec![true; count];
    if home.map_filters == MapFocus::Only {
        // The open folder stays, even when nothing in it is listed.
        let opened = |index: usize| {
            app.library_folder
                .as_ref()
                .is_some_and(|id| raw[index].kind == Kind::Folder(id.clone()))
        };
        for index in 1..count {
            keep[index] = (listed[index] || opened(index)) && keep[parent_of(index)];
        }
    }
    let folder = app.library_folder.as_ref().and_then(|id| {
        (1..count).find(|index| keep[*index] && raw[*index].kind == Kind::Folder(id.clone()))
    });
    let mut inside = vec![folder.is_none(); count];
    if let Some(folder) = folder {
        for index in folder..count {
            inside[index] = index == folder || (index > folder && inside[parent_of(index)]);
        }
        if home.map_folder == MapFocus::Only {
            for index in 0..count {
                keep[index] &= inside[index];
            }
        }
    }
    let circles = app.map_layout(side) == MapLayout::Circles;
    let root = if circles && home.map_folder == MapFocus::Zoom {
        0
    } else {
        folder.unwrap_or(0)
    };
    // From the root down: each node's own children, then the way back out.
    let mut nodes: Vec<Node> = Vec::with_capacity(count);
    let mut stack: Vec<(usize, Option<usize>, Option<usize>)> = vec![(root, None, None)];
    while let Some((index, from, parent)) = stack.pop() {
        let at = nodes.len();
        let mut node = raw[index].clone();
        node.children = Vec::new();
        node.parent = parent;
        node.depth = parent.map_or(0, |parent| nodes[parent].depth + 1);
        // The root and the open folder are in focus; the root is not when
        // the folder is open inside it, as in circles.
        node.focus = (index == root && inside[index])
            || Some(index) == folder
            || (listed[index] && inside[index]);
        node.away = !inside[index];
        nodes.push(node);
        if let Some(parent) = parent {
            nodes[parent].children.push(at);
        }
        let mut next: Vec<usize> = raw[index]
            .children
            .iter()
            .copied()
            .filter(|child| keep[*child] && Some(*child) != from)
            .collect();
        if let Some(up) = raw[index].parent
            && keep[up]
            && Some(up) != from
        {
            next.push(up);
        }
        for child in next.into_iter().rev() {
            stack.push((child, Some(index), Some(at)));
        }
    }
    let deepest = nodes
        .iter()
        .map(|node| node.depth)
        .max()
        .unwrap_or(0)
        .min(6);
    for node in &mut nodes {
        let height = deepest.saturating_sub(node.depth) as f32;
        node.radius = if node.depth == 0 {
            10.0 + 3.0 * height
        } else if node.holds() {
            7.0 + 3.0 * height
        } else {
            let songs = node.songs.map_or(0.0, |songs| (songs as f32).sqrt() * 0.2);
            4.5 + 1.6 * height + songs.min(3.0)
        };
    }
    if home.map_listening {
        size_by_listening(&mut nodes);
    }
    nodes
}

/// What a node's listening time is counted under: where its songs were
/// played from. Folders and the rest add up what they hold.
fn listening_key(kind: &Kind) -> Option<String> {
    let Kind::Item(page) = kind else {
        return None;
    };
    Some(match page {
        Page::LikedSongs => crate::history::context_key(":collection"),
        Page::Playlist(id) => format!("spotify:playlist:{id}"),
        Page::Album(id) => format!("spotify:album:{id}"),
        Page::Artist(id) => format!("spotify:artist:{id}"),
        Page::Show(id) => format!("spotify:show:{id}"),
        _ => return None,
    })
}

/// The least radius a node takes when sized by listening, one that holds
/// others or not, and the radius of the node listened to most.
const QUIET: f32 = 4.0;
const QUIET_FOLDER: f32 = 6.0;
const LOUDEST: f32 = 24.0;

/// Sizes every node but the root so its area grows with the time listened
/// to it: one never played is small, the one played most is largest. What
/// holds others is weighed against the others that hold, and the rest
/// against the rest, so a folder's sum never shrinks what is in it. The
/// Library, whether at the root or the way back out, holds everything and
/// keeps its own size.
fn size_by_listening(nodes: &mut [Node]) {
    let weighed = |node: &Node| node.kind != Kind::Library && !node.away;
    let most = |holds: bool| {
        nodes
            .iter()
            .skip(1)
            .filter(|node| weighed(node) && node.holds() == holds)
            .filter_map(|node| node.listened)
            .max()
            .unwrap_or(0)
    };
    let (most_holding, most_held) = (most(true), most(false));
    for node in nodes.iter_mut().skip(1) {
        if node.kind == Kind::Library {
            continue;
        }
        let (least, most) = if node.holds() {
            (QUIET_FOLDER, most_holding)
        } else {
            (QUIET, most_held)
        };
        let share = match node.listened {
            Some(time) if most > 0 => (time as f32 / most as f32).min(1.0),
            _ => 0.0,
        };
        node.radius = (least * least + (LOUDEST * LOUDEST - least * least) * share).sqrt();
    }
}

/// The round tree: the root in the middle and each level of folders a ring
/// the same step further out than the one inside it, so every branch reaches
/// out as far as every other. Each folder takes as much of the circle as
/// it, or the folders under it on any ring further out, needs there, and
/// the step is the shortest that lets nothing overlap. What a node holds
/// that holds nothing itself, its playlists, albums and the like, is packed
/// close by it, what is in focus nearest: round a folder that has folders
/// further out, and just beyond one that has none, out of the way of the
/// rings inside, so a large pile does not push every ring apart. The way
/// back out of an open folder starts on a ring of its own, `outside` times
/// as far as the folder reaches, past what a view fitted to it shows.
#[cfg(test)]
pub(crate) fn radial(nodes: &[Node], outside: f32) -> Vec<Place> {
    arrange(nodes, outside, Arrange::default()).0
}

/// How the tree lays out what folders hold.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) struct Arrange {
    pub(crate) leaves: crate::settings::MapLeaves,
    /// What lies loose beside folders takes a branch of its own.
    pub(crate) loose: bool,
    /// That branch ends halfway to the ring of the folders beside it.
    pub(crate) near: bool,
}

/// How many playlists the tree's Line lays in one line before a folder's
/// go in rows across its slice instead.
const LINE_HOLDS: usize = 8;

impl Arrange {
    /// How many of a folder's `held` playlists the row nearest the centre
    /// has at least, where they lie in rows across the folder's slice: all
    /// of a grid, a square block's worth, and a line too long for one, a
    /// third of that, so its slice is narrow and long.
    fn first_row(self, held: usize) -> Option<usize> {
        use crate::settings::MapLeaves;
        match self.leaves {
            MapLeaves::Grid => Some(((held as f32).sqrt().ceil() as usize).max(1)),
            MapLeaves::Line if held > LINE_HOLDS => {
                let rows = ((3.0 * held as f32).sqrt().ceil() as usize).max(LINE_HOLDS);
                Some(held.div_ceil(rows))
            }
            MapLeaves::Line | MapLeaves::Clump => None,
        }
    }
}

impl Default for Arrange {
    fn default() -> Self {
        Self {
            leaves: crate::settings::MapLeaves::Clump,
            loose: false,
            near: false,
        }
    }
}

/// A branch with no node of its own: what lies loose beside folders,
/// from the parent at this index out to the place given.
/// From the parent at the first index, holding the one at the second
/// first, out to the place given, across a slice this many radians wide.
pub(crate) type Spoke = (usize, usize, Place, f32);

/// A part of a ring round the root: from `inner` out to `outer`, across
/// the angles `from` to `to`, in radians.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Wedge {
    pub(crate) inner: f32,
    pub(crate) outer: f32,
    pub(crate) from: f32,
    pub(crate) to: f32,
}

/// How far `at` lies round the root from the angle `towards`, from -PI
/// to PI.
fn turn_from(at: Vec2, towards: f32) -> f32 {
    (at.y.atan2(at.x) - towards + PI).rem_euclid(TAU) - PI
}

/// The angles either side of `at` that a circle `reach` across takes.
fn spread_of(at: Vec2, reach: f32) -> f32 {
    (reach / at.length().max(1.0)).min(PI / 2.0)
}

/// A folder's wedge, its outer edge left to the caller: from just inside
/// its own node, `own` with its reach, across the angles it and all it
/// `held` take round the root.
pub(crate) fn folder_wedge(own: (Vec2, f32), held: &[(Vec2, f32)]) -> Wedge {
    let towards = own.0.y.atan2(own.0.x);
    let spread = spread_of(own.0, own.1);
    let (mut least, mut most) = (-spread, spread);
    let mut inner = own.0.length() - own.1;
    for (at, reach) in held {
        let turn = turn_from(*at, towards);
        let spread = spread_of(*at, *reach);
        least = least.min(turn - spread);
        most = most.max(turn + spread);
        inner = inner.min(at.length() - reach);
    }
    Wedge {
        inner: inner.max(0.0),
        outer: 0.0,
        from: towards + least,
        to: towards + most,
    }
}

/// The wedge of the box behind what lies loose, its outer edge left to
/// the caller: round the spoke's end `hub`, across its slice `span` wide,
/// starting on the ring the folders `beside` it start on, and keeping
/// from each nearest of them the gap they keep from each other; never
/// leaving out any of what it `held`, each where it is with its reach.
pub(crate) fn loose_wedge(
    hub: Vec2,
    span: f32,
    held: &[(Vec2, f32, f32)],
    beside: &[Wedge],
) -> Wedge {
    let towards = hub.y.atan2(hub.x);
    let half = (span / 2.0).min(PI);
    // The folders beside it, by their angles from the spoke.
    let mut around: Vec<(f32, f32)> = beside
        .iter()
        .map(|wedge| {
            let middle = turn_from(
                vec2(
                    ((wedge.from + wedge.to) / 2.0).cos(),
                    ((wedge.from + wedge.to) / 2.0).sin(),
                ),
                towards,
            );
            let width = wedge.to - wedge.from;
            (middle - width / 2.0, middle + width / 2.0)
        })
        .collect();
    around.sort_by(|a, b| a.0.total_cmp(&b.0));
    // The gap they keep from each other, the middle one of those there are;
    // where they meet edge to edge, none.
    let mut gaps: Vec<f32> = around
        .windows(2)
        .map(|pair| pair[1].0 - pair[0].1)
        .collect();
    gaps.sort_by(f32::total_cmp);
    let gap = gaps.get(gaps.len() / 2).copied().unwrap_or(0.0).max(0.0);
    // Its slice, or as far as the gap from its nearest neighbours, looked
    // for within a slice's width past its own.
    let left = around
        .iter()
        .filter(|(from, to)| from + to < 0.0 && *to > -3.0 * half)
        .map(|(_, to)| *to)
        .fold(None, |best: Option<f32>, to| {
            Some(best.map_or(to, |best| best.max(to)))
        });
    let right = around
        .iter()
        .filter(|(from, to)| from + to > 0.0 && *from < 3.0 * half)
        .map(|(from, _)| *from)
        .fold(None, |best: Option<f32>, from| {
            Some(best.map_or(from, |best| best.min(from)))
        });
    let mut least = left.map_or(-half, |to| to + gap);
    let mut most = right.map_or(half, |from| from - gap);
    let mut inner = beside
        .iter()
        .map(|wedge| wedge.inner)
        .fold(hub.length() - 4.0, f32::min);
    for (at, reach, _) in held {
        let turn = turn_from(*at, towards);
        let spread = spread_of(*at, *reach);
        least = least.min(turn - spread);
        most = most.max(turn + spread);
        inner = inner.min(at.length() - reach - BAND_ROOM);
    }
    // What it holds may reach past the gap on one side: then the same on
    // the other, so it sits evenly between them.
    if let (Some(left), Some(right)) = (left, right) {
        let even = (least - left).min(right - most);
        least = left + even;
        most = right - even;
    }
    Wedge {
        inner: inner.max(0.0),
        outer: 0.0,
        from: towards + least,
        to: towards + most,
    }
}

/// The tree, laid out as `how` says: a place for each node, and the
/// spokes of the branches that hold what lies loose.
pub(crate) fn arrange(given: &[Node], outside: f32, how: Arrange) -> (Vec<Place>, Vec<Spoke>) {
    let real = given.len();
    if real == 0 {
        return (Vec::new(), Vec::new());
    }
    // What lies loose beside folders moves onto a branch of its own: a
    // node with no size, after the rest, that is never drawn.
    let mut owned: Vec<Node> = given.to_vec();
    let mut near = vec![false; real];
    if how.loose {
        let holds = |index: usize| index == 0 || given[index].container();
        for index in 0..real {
            let leaves: Vec<usize> = given[index]
                .children
                .iter()
                .copied()
                .filter(|child| !holds(*child))
                .collect();
            if leaves.is_empty() || leaves.len() == given[index].children.len() {
                continue;
            }
            let hub = owned.len();
            let mut node = given[index].clone();
            node.key = format!("{}\u{1f}loose", given[index].key);
            node.radius = 0.0;
            node.parent = Some(index);
            node.depth += 1;
            node.focus = leaves.iter().any(|leaf| given[*leaf].focus);
            node.away = leaves.iter().all(|leaf| given[*leaf].away);
            node.children = leaves.clone();
            owned.push(node);
            near.push(how.near);
            for leaf in &leaves {
                owned[*leaf].parent = Some(hub);
            }
            // In the folder's order, where its first loose one was.
            let first = given[index]
                .children
                .iter()
                .position(|child| leaves.contains(child))
                .unwrap_or(0);
            let mut children: Vec<usize> = given[index]
                .children
                .iter()
                .copied()
                .filter(|child| !leaves.contains(child))
                .collect();
            children.insert(first.min(children.len()), hub);
            owned[index].children = children;
        }
    }
    let nodes = owned.as_slice();
    let count = nodes.len();
    // What the map is not about waits further out, on the way out: what
    // is outside the open folder, and what the Library's filters leave
    // out, with nothing they list under it.
    fn listed(nodes: &[Node], index: usize) -> bool {
        nodes[index].focus || nodes[index].children.iter().any(|kid| listed(nodes, *kid))
    }
    let aside: Vec<bool> = (0..count)
        .map(|index| index != 0 && (nodes[index].away || !listed(nodes, index)))
        .collect();
    let branch = |index: usize| index == 0 || nodes[index].container();
    let branches = |index: usize| {
        nodes[index]
            .children
            .iter()
            .copied()
            .filter(|child| branch(*child))
            .collect::<Vec<usize>>()
    };
    // Each branch's pile, laid out facing away from the root: how far it
    // reaches in towards the root and out past the branch, and the circles,
    // as a size and a distance beyond the branch, it takes on its ring.
    let mut offset = vec![Vec2::ZERO; count];
    let mut inner = vec![0.0f32; count];
    let mut outer = vec![0.0f32; count];
    let mut bulk = vec![[(0.0f32, 0.0f32); 2]; count];
    for index in (0..count).filter(|index| branch(*index)) {
        let mut leaves: Vec<usize> = nodes[index]
            .children
            .iter()
            .copied()
            .filter(|child| !branch(*child))
            .collect();
        leaves.sort_by_key(|leaf| !nodes[*leaf].focus);
        let own = if nodes[index].radius > 0.0 {
            nodes[index].radius + GAP / 2.0
        } else {
            0.0
        };
        let sizes = |leaves: &[usize]| {
            leaves
                .iter()
                .map(|leaf| nodes[*leaf].radius + GAP / 2.0)
                .collect::<Vec<f32>>()
        };
        let widest = sizes(&leaves).into_iter().fold(0.0f32, f32::max);
        if leaves.is_empty() {
            inner[index] = own;
            outer[index] = own;
            bulk[index] = [(own, 0.0), (0.0, 0.0)];
        } else if let Some(columns) = how.first_row(leaves.len()) {
            // In rows across the slice, each wide enough for a name: here
            // only as much as the slice must hold, a block as wide as its
            // first row; once the slices are shared out the rows follow
            // them.
            let across = widest * 3.6;
            let along = widest * 2.8;
            for (at, leaf) in leaves.iter().enumerate() {
                let (row, column) = (at / columns, at % columns);
                let in_row = columns.min(leaves.len() - row * columns);
                offset[*leaf] = vec2(
                    own + along * (row as f32 + 0.5),
                    (column as f32 - (in_row as f32 - 1.0) / 2.0) * across,
                );
            }
            let rows = leaves.len().div_ceil(columns);
            inner[index] = own;
            outer[index] = own + along * rows as f32;
            bulk[index] = [(own, 0.0), (across * columns as f32 / 2.0, own + along / 2.0)];
        } else if how.leaves == crate::settings::MapLeaves::Line {
            // In a line out from the branch, in the Library's order, with
            // room under each for its name.
            let along = widest * 2.6;
            for (at, leaf) in leaves.iter().enumerate() {
                offset[*leaf] = vec2(own + along * (at as f32 + 0.5), 0.0);
            }
            inner[index] = own;
            outer[index] = own + along * leaves.len() as f32;
            bulk[index] = [(own, 0.0), (widest, own + along / 2.0)];
        } else if index != 0 && branches(index).is_empty() {
            let (centres, enclosing) = pack(&sizes(&leaves));
            let lift = own + enclosing;
            for (leaf, centre) in leaves.iter().zip(centres) {
                offset[*leaf] = centre + vec2(lift, 0.0);
            }
            inner[index] = own;
            outer[index] = lift + enclosing;
            bulk[index] = [(own, 0.0), (enclosing, lift)];
        } else {
            let mut radii = vec![own];
            radii.extend(sizes(&leaves));
            let (centres, _) = pack(&radii);
            let middle = centres[0];
            let mut extent = own;
            for ((leaf, centre), radius) in leaves.iter().zip(&centres[1..]).zip(&radii[1..]) {
                offset[*leaf] = *centre - middle;
                extent = extent.max(offset[*leaf].length() + radius);
            }
            inner[index] = extent;
            outer[index] = extent;
            bulk[index] = [(extent, 0.0), (0.0, 0.0)];
        }
    }
    // Rings: a level of branches each, the way out past the rest.
    let mut level = vec![0usize; count];
    for index in 1..count {
        level[index] = level[nodes[index].parent.unwrap_or(0)] + 1;
    }
    let home = (0..count)
        .filter(|index| branch(*index) && !aside[*index])
        .map(|index| level[index])
        .max()
        .unwrap_or(0);
    let mut ring = vec![0usize; count];
    for index in (1..count).filter(|index| branch(*index)) {
        let parent = nodes[index].parent.unwrap_or(0);
        ring[index] = if aside[index] && !aside[parent] {
            (ring[parent] + 1).max(home + 2)
        } else {
            ring[parent] + 1
        };
    }
    let rings = ring.iter().max().copied().unwrap_or(0) + 1;
    // How far out a branch ends: on its ring, or, nearer, halfway there
    // from its parent's.
    let reach = |distance: &[f32], index: usize| {
        let at = distance[ring[index]];
        if near[index] {
            let from = distance[ring[nodes[index].parent.unwrap_or(0)]];
            from + (at - from) / 2.0
        } else {
            at
        }
    };
    // How far each ring's piles reach in, and, beside the open folder, out.
    let mut widest_in = vec![0.0f32; rings];
    let mut near_out = vec![0.0f32; rings];
    for index in (0..count).filter(|index| branch(*index)) {
        widest_in[ring[index]] = widest_in[ring[index]].max(inner[index]);
        if !aside[index] {
            near_out[ring[index]] = near_out[ring[index]].max(outer[index]);
        }
    }
    // The rings a step apart; the way out starts past everything beside
    // the open folder, and at least `push` from the root.
    let spaced = |step: f32, push: f32| {
        let mut distance = vec![0.0f32; rings];
        let mut reach = near_out[0];
        for k in 1..rings {
            let mut out = distance[k - 1] + step;
            if k == home + 2 && widest_in[k] > 0.0 {
                out = out
                    .max(reach * outside + widest_in[k] + GAP * 6.0)
                    .max(push);
            }
            distance[k] = out;
            if k <= home {
                reach = reach.max(out + near_out[k]);
            }
        }
        distance
    };
    // The angle each branch needs: for itself on its ring, or for the
    // branches under it, whichever is more.
    let needs = |distance: &[f32]| {
        let mut need = vec![0.0f32; count];
        for index in (1..count).rev().filter(|index| branch(*index)) {
            let at = reach(distance, index);
            let mut own = 0.0f32;
            for (size, lift) in bulk[index] {
                if size > 0.0 {
                    let ratio = size / (at + lift).max(1e-3);
                    own = own.max(if ratio >= 1.0 {
                        TAU
                    } else {
                        2.0 * ratio.asin()
                    });
                }
            }
            let under: f32 = branches(index).iter().map(|kid| need[*kid]).sum();
            need[index] = own.max(under);
        }
        need
    };
    // The shortest step that fits, found by doubling and halving.
    let least = |from: f32, fits: &dyn Fn(f32) -> bool| {
        if fits(from) {
            return from;
        }
        let (mut low, mut high) = (from, from * 2.0);
        for _ in 0..40 {
            if fits(high) {
                break;
            }
            low = high;
            high *= 2.0;
        }
        for _ in 0..24 {
            let middle = (low + high) / 2.0;
            if fits(middle) {
                high = middle;
            } else {
                low = middle;
            }
        }
        high
    };
    // What is beside the open folder sets the step; the way back out to
    // the rest of the Library keeps a slice of the circle and moves out
    // until it fits that, so it never spreads the folder's own tree.
    let (near_top, out_top): (Vec<usize>, Vec<usize>) =
        branches(0).into_iter().partition(|kid| !aside[*kid]);
    let room = if out_top.is_empty() { TAU } else { TAU * 0.9 };
    let sum = |need: &[f32], kids: &[usize]| kids.iter().map(|kid| need[*kid]).sum::<f32>();
    // The step clears each branch's pile from its folders' on the next
    // ring, with a band between for the branches to turn in.
    let mut step = GAP * 2.0;
    for index in (1..count).filter(|index| branch(*index)) {
        let parent = nodes[index].parent.unwrap_or(0);
        if ring[index] == ring[parent] + 1 {
            step = step.max(outer[parent] + inner[index] + GAP);
        }
    }
    let step = least(step, &|step| {
        sum(&needs(&spaced(step, 0.0)), &near_top) <= room
    });
    let near = sum(&needs(&spaced(step, 0.0)), &near_top);
    let way_out = if out_top.is_empty() {
        0.0
    } else {
        (TAU - near).clamp(TAU * 0.1, TAU * 0.25)
    };
    let mut push = 0.0;
    if !out_top.is_empty() && home + 2 < rings {
        let from = spaced(step, 0.0)[home + 2];
        push = least(from, &|push| {
            sum(&needs(&spaced(step, push)), &out_top) <= way_out
        });
    }
    let distance = spaced(step, push);
    let need = needs(&distance);
    // Each branch its share of its parent's, what is spare going by need;
    // round the open folder, the way out takes its slice and the rest goes
    // to what is beside the folder.
    let mut start = vec![-PI / 2.0; count];
    let mut span = vec![TAU; count];
    for index in (0..count).filter(|index| branch(*index)) {
        let kids = branches(index);
        if kids.is_empty() {
            continue;
        }
        let parted = index == 0 && !out_top.is_empty();
        let (whole, wanted) = if parted {
            (span[index] - way_out, near)
        } else {
            (span[index], sum(&need, &kids))
        };
        let spare = (whole - wanted).max(0.0);
        let out_need = sum(&need, &out_top);
        let mut angle = start[index];
        for &kid in &kids {
            span[kid] = if parted && aside[kid] {
                if out_need > 0.0 {
                    way_out * need[kid] / out_need
                } else {
                    way_out / out_top.len() as f32
                }
            } else if wanted > 0.0 {
                need[kid] + spare * need[kid] / wanted
            } else {
                let shared = if parted { near_top.len() } else { kids.len() };
                spare / shared.max(1) as f32
            };
            start[kid] = angle;
            angle += span[kid];
        }
    }
    let mut places = vec![Place::default(); count];
    let mut facing = vec![0.0f32; count];
    // Branches first, then what they hold, which may come before them.
    let order = (0..count)
        .filter(|index| branch(*index))
        .chain((0..count).filter(|index| !branch(*index)));
    for index in order {
        let radius = nodes[index].radius;
        let parent = nodes[index].parent.unwrap_or(0);
        places[index] = if index == 0 {
            Place {
                at: Vec2::ZERO,
                radius,
                elbow: 0.0,
            }
        } else if branch(index) {
            let k = ring[index];
            let angle = start[index] + span[index] / 2.0;
            facing[index] = angle;
            // The branch turns in the empty band between its parent's pile
            // and the folders beside it on this ring.
            let beside = branches(parent)
                .into_iter()
                .filter(|kid| ring[*kid] == k)
                .map(|kid| inner[kid])
                .fold(0.0f32, f32::max);
            let turn = (distance[ring[parent]] + outer[parent] + distance[k] - beside) / 2.0;
            let at = reach(&distance, index);
            Place {
                at: vec2(angle.cos(), angle.sin()) * at,
                radius,
                elbow: turn.min(at) / at.max(1e-3),
            }
        } else {
            let (sin, cos) = facing[parent].sin_cos();
            let local = offset[index];
            Place {
                at: places[parent].at
                    + vec2(local.x * cos - local.y * sin, local.x * sin + local.y * cos),
                radius,
                elbow: 0.0,
            }
        };
    }
    // Rows, in a grid or a long line, are arcs across the folder's whole
    // slice, out from the branch, each holding as many as its arc has room for, so
    // the rows grow as the slice widens; what the folder holds is shared
    // among them by that room, so every row is as full as the others and
    // reaches from one edge of the slice to the other.
    if how.leaves != crate::settings::MapLeaves::Clump {
        for index in (0..count).filter(|index| branch(*index)) {
            let mut leaves: Vec<usize> = nodes[index]
                .children
                .iter()
                .copied()
                .filter(|child| !branch(*child))
                .collect();
            if leaves.is_empty() || how.first_row(leaves.len()).is_none() {
                continue;
            }
            leaves.sort_by_key(|leaf| !nodes[*leaf].focus);
            let own = if nodes[index].radius > 0.0 {
                nodes[index].radius + GAP / 2.0
            } else {
                0.0
            };
            let widest = leaves
                .iter()
                .map(|leaf| nodes[*leaf].radius + GAP / 2.0)
                .fold(0.0f32, f32::max);
            let (across, along) = (widest * 3.6, widest * 2.8);
            let from = places[index].at.length() + own;
            let mut room = Vec::new();
            while room.iter().sum::<usize>() < leaves.len() {
                let at = from + along * (room.len() as f32 + 0.5);
                room.push(((at * span[index] / across).floor() as usize).max(1));
            }
            let whole: usize = room.iter().sum();
            let mut rows: Vec<usize> = room
                .iter()
                .map(|fits| (leaves.len() * fits / whole).max(1).min(*fits))
                .collect();
            // What rounding left over goes to the rows with room, outer first.
            let mut left = leaves.len() as isize - rows.iter().sum::<usize>() as isize;
            while left != 0 {
                for row in (0..rows.len()).rev() {
                    if left > 0 && rows[row] < room[row] {
                        rows[row] += 1;
                        left -= 1;
                    } else if left < 0 && rows[row] > 1 {
                        rows[row] -= 1;
                        left += 1;
                    }
                }
            }
            let mut next = leaves.iter();
            for (row, held) in rows.iter().enumerate() {
                let at = from + along * (row as f32 + 0.5);
                for column in 0..*held {
                    let angle = start[index] + span[index] * (column as f32 + 0.5) / *held as f32;
                    if let Some(leaf) = next.next() {
                        places[*leaf].at = vec2(angle.cos(), angle.sin()) * at;
                    }
                }
            }
        }
    }
    let spokes = (real..count)
        .map(|hub| {
            (
                nodes[hub].parent.unwrap_or(0),
                nodes[hub].children[0],
                places[hub],
                span[hub],
            )
        })
        .collect();
    places.truncate(real);
    (places, spokes)
}

/// Circles in circles: each folder around everything it holds, packed
/// tight in the sidebar's order, what is in focus first and so nearest
/// the middle. A folder's place is its whole circle. An open folder inside
/// what is out of focus keeps clear room around it, `outside` times its
/// size, so a view fitted to it shows nothing else.
pub(crate) fn nested(nodes: &[Node], outside: f32) -> Vec<Place> {
    let count = nodes.len();
    let mut offset = vec![Vec2::ZERO; count];
    let mut size = vec![0.0f32; count];
    for index in (0..count).rev() {
        let node = &nodes[index];
        if node.children.is_empty() {
            // An empty folder keeps room for its name.
            size[index] = if node.container() {
                (NAME_BAND / 2.0 + GAP).max(node.radius)
            } else {
                node.radius
            };
            continue;
        }
        let mut order = node.children.clone();
        order.sort_by_key(|child| !nodes[*child].focus);
        let radii: Vec<f32> = order
            .iter()
            .map(|child| {
                let clear = if !nodes[*child].away && node.away {
                    outside
                } else {
                    1.0
                };
                size[*child] * clear + GAP / 2.0
            })
            .collect();
        let (centres, enclosing) = pack(&radii);
        // What it holds sits low enough to leave a band at the top for
        // the folder's name.
        for (child, centre) in order.iter().zip(centres) {
            offset[*child] = centre + vec2(0.0, NAME_BAND / 2.0);
        }
        size[index] = (enclosing + NAME_BAND / 2.0 + GAP).max(node.radius);
    }
    let mut places = vec![Place::default(); count];
    for index in 0..count {
        let at = nodes[index]
            .parent
            .map_or(Vec2::ZERO, |parent| places[parent].at + offset[index]);
        places[index] = Place {
            at,
            radius: size[index],
            elbow: 0.0,
        };
    }
    places
}

/// Packs circles of `radii` side by side, each touching two placed before
/// it as near the middle as it fits (d3's front-chain packing), and returns
/// their centres around the middle of a circle enclosing them all, and
/// that circle's radius.
pub(crate) fn pack(radii: &[f32]) -> (Vec<Vec2>, f32) {
    let count = radii.len();
    let mut at = vec![Vec2::ZERO; count];
    if count == 0 {
        return (at, 0.0);
    }
    if count > 1 {
        at[0] = vec2(-radii[1], 0.0);
        at[1] = vec2(radii[0], 0.0);
    }
    if count > 2 {
        at[2] = touching(at[1], radii[1], at[0], radii[0], radii[2]);
        let mut next = vec![0usize; count];
        let mut previous = vec![0usize; count];
        let (mut a, mut b) = (0usize, 1usize);
        next[0] = 1;
        previous[2] = 1;
        next[1] = 2;
        previous[0] = 2;
        next[2] = 0;
        previous[1] = 0;
        let overlaps = |at: &[Vec2], x: usize, y: usize| {
            let reach = radii[x] + radii[y] - 1e-3;
            reach > 0.0 && reach * reach > (at[y] - at[x]).length_sq()
        };
        let score = |at: &[Vec2], next: &[usize], x: usize| {
            let y = next[x];
            let sum = radii[x] + radii[y];
            ((at[x] * radii[y] + at[y] * radii[x]) / sum).length_sq()
        };
        let mut index = 3;
        // Rounding could in theory keep a circle retrying; past this many
        // tries it takes the place it has.
        let mut tries = 0usize;
        'place: while index < count {
            at[index] = touching(at[a], radii[a], at[b], radii[b], radii[index]);
            let (mut j, mut k) = (next[b], previous[a]);
            let (mut sj, mut sk) = (radii[b], radii[a]);
            tries += 1;
            if tries <= count + 16 {
                loop {
                    if sj <= sk {
                        if overlaps(&at, j, index) {
                            b = j;
                            next[a] = b;
                            previous[b] = a;
                            continue 'place;
                        }
                        sj += radii[j];
                        j = next[j];
                    } else {
                        if overlaps(&at, k, index) {
                            a = k;
                            next[a] = b;
                            previous[b] = a;
                            continue 'place;
                        }
                        sk += radii[k];
                        k = previous[k];
                    }
                    if j == next[k] {
                        break;
                    }
                }
            }
            tries = 0;
            previous[index] = a;
            next[index] = b;
            next[a] = index;
            previous[b] = index;
            b = index;
            let (mut best, mut best_score) = (a, score(&at, &next, a));
            let mut c = next[index];
            while c != b {
                let s = score(&at, &next, c);
                if s < best_score {
                    best = c;
                    best_score = s;
                }
                c = next[c];
            }
            a = best;
            b = next[a];
            index += 1;
        }
    }
    // A small circle around them all: step toward the farthest edge, less
    // each time (Bădoiu and Clarkson), then centre them in it.
    let mut centre = at[0];
    for step in 1..=96 {
        let far = (0..count)
            .max_by(|x, y| {
                let reach = |i: usize| (at[i] - centre).length() + radii[i];
                reach(*x).total_cmp(&reach(*y))
            })
            .unwrap_or(0);
        let outward = (at[far] - centre).normalized();
        let edge = at[far]
            + if outward.is_finite() {
                outward
            } else {
                Vec2::X
            } * radii[far];
        centre += (edge - centre) / (step as f32 + 1.0);
    }
    let enclosing = (0..count)
        .map(|i| (at[i] - centre).length() + radii[i])
        .fold(0.0f32, f32::max);
    for point in &mut at {
        *point -= centre;
    }
    (at, enclosing)
}

/// Where a circle of radius `rc` touches both the circle at `b` and the one
/// at `a`, on the left of the way from `a` to `b`.
fn touching(b: Vec2, rb: f32, a: Vec2, ra: f32, rc: f32) -> Vec2 {
    let d = b - a;
    let d2 = d.length_sq();
    if d2 <= 0.0 {
        return a + vec2(rc, 0.0);
    }
    let a2 = (ra + rc) * (ra + rc);
    let b2 = (rb + rc) * (rb + rc);
    if a2 > b2 {
        let x = (d2 + b2 - a2) / (2.0 * d2);
        let y = (b2 / d2 - x * x).max(0.0).sqrt();
        vec2(b.x - x * d.x - y * d.y, b.y - x * d.y + y * d.x)
    } else {
        let x = (d2 + a2 - b2) / (2.0 * d2);
        let y = (a2 / d2 - x * x).max(0.0).sqrt();
        vec2(a.x + x * d.x - y * d.y, a.y + x * d.y + y * d.x)
    }
}

/// Grows `hovered` to `grown` and moves its neighbours out of its way,
/// each keeping the usual gap to it and to the others. In circles only its
/// own folder's other contents move, and they stay inside it; there it
/// grows to no more than a third of its folder, so they still fit.
pub(crate) fn make_room(
    places: &mut [Place],
    nodes: &[Node],
    hovered: usize,
    grown: f32,
    circles: bool,
) {
    let parent = nodes[hovered].parent;
    let grown = match parent {
        Some(parent) if circles => grown
            .min(places[parent].radius * 0.34)
            .max(places[hovered].radius),
        _ => grown,
    };
    places[hovered].radius = grown;
    let centre = places[hovered].at;
    let reach = grown * 3.0 + 80.0;
    // In circles the whole folder takes part, since what steps aside is
    // kept inside it.
    let mut near: Vec<usize> = (0..places.len())
        .filter(|index| {
            if circles {
                *index == hovered || nodes[*index].parent == parent
            } else {
                (places[*index].at - centre).length() < reach + places[*index].radius
            }
        })
        .collect();
    // Zoomed far out a grown node is large on the map; the nearest few
    // hundred are as far as moving goes, to keep each frame quick.
    if near.len() > 300 {
        near.sort_by(|x, y| {
            (places[*x].at - centre)
                .length_sq()
                .total_cmp(&(places[*y].at - centre).length_sq())
        });
        near.truncate(300);
    }
    let movable = |index: usize| index != hovered && index != 0;
    let before: Vec<Vec2> = near.iter().map(|index| places[*index].at).collect();
    // Each pass parts what overlaps, then, in circles, brings back inside
    // the folder what was pushed out; it ends once nothing moves more than
    // a tenth of a unit.
    for _ in 0..48 {
        let mut largest = 0.0f32;
        for (position, &x) in near.iter().enumerate() {
            for &y in &near[position + 1..] {
                let apart = places[y].at - places[x].at;
                let distance = apart.length();
                let want = places[x].radius + places[y].radius + GAP;
                if distance >= want - 0.01 {
                    continue;
                }
                let direction = if distance > 1e-3 {
                    apart / distance
                } else {
                    let angle = angle_of(&nodes[y].key);
                    vec2(angle.cos(), angle.sin())
                };
                let push = want - distance;
                largest = largest.max(push);
                match (movable(x), movable(y)) {
                    (true, true) => {
                        places[x].at -= direction * push / 2.0;
                        places[y].at += direction * push / 2.0;
                    }
                    (false, true) => places[y].at += direction * push,
                    (true, false) => places[x].at -= direction * push,
                    (false, false) => continue,
                }
            }
        }
        if circles && let Some(parent) = parent {
            let room = places[parent];
            for &index in &near {
                if !movable(index) {
                    continue;
                }
                let off = places[index].at - room.at;
                let most = (room.radius - places[index].radius - GAP / 2.0).max(0.0);
                if off.length() > most + 0.01 {
                    largest = largest.max(off.length() - most);
                    places[index].at = room.at + off.normalized() * most;
                }
            }
        }
        if largest < 0.1 {
            break;
        }
    }
    // In circles a folder that stepped aside takes everything it holds
    // with it; they follow it in the order, deeper than it.
    if circles {
        for (&index, from) in near.iter().zip(before) {
            let shift = places[index].at - from;
            if nodes[index].children.is_empty() || shift == Vec2::ZERO {
                continue;
            }
            let depth = nodes[index].depth;
            for inner in index + 1..nodes.len() {
                if nodes[inner].depth <= depth {
                    break;
                }
                places[inner].at += shift;
            }
        }
    }
}

/// A stable angle for a key, to part two nodes on the same spot.
fn angle_of(key: &str) -> f32 {
    let hash = key.bytes().fold(2_166_136_261u32, |hash, byte| {
        (hash ^ u32::from(byte)).wrapping_mul(16_777_619)
    });
    (hash % 6283) as f32 / 1000.0
}

/// What the layout is worked out from, so it is worked out again only when
/// that changes.
fn shape_of(nodes: &[Node], layout: MapLayout, outside: f32) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    layout.hash(&mut hasher);
    outside.to_bits().hash(&mut hasher);
    for node in nodes {
        node.key.hash(&mut hasher);
        node.parent.hash(&mut hasher);
        node.focus.hash(&mut hasher);
        node.radius.to_bits().hash(&mut hasher);
    }
    hasher.finish()
}

/// What the view is fitted to: the layout, the open folder and the
/// Library's choices. The Library itself changing, a page of albums
/// arriving or a playlist renamed, keeps a view moved by hand.
fn focus_of(app: &App, side: bool) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    let settings = &app.settings;
    app.map_layout(side).hash(&mut hasher);
    settings.home.map_listening.hash(&mut hasher);
    format!(
        "{:?}{:?}",
        settings.home.map_folder, settings.home.map_filters
    )
    .hash(&mut hasher);
    app.library_folder.hash(&mut hasher);
    format!("{:?}", settings.library_kinds).hash(&mut hasher);
    settings.library_by_you.hash(&mut hasher);
    settings.library_group_kinds.hash(&mut hasher);
    if !settings.home.map_highlight {
        app.library.filter.trim().hash(&mut hasher);
    }
    hasher.finish()
}

/// The room left round what the view shows, for names; and for the bands
/// beyond them, where folders' colours end with their folders.
const VIEW_ROOM: f32 = 56.0;
const VIEW_ROOM_FITTED: f32 = 130.0;

/// The pan and zoom that show everything in focus in `size` less its
/// `margin`, or with `whole` everything there is, with the map turned
/// by `turn`. In circles the Library around it all is framed by what is in
/// focus inside it, not by its whole circle.
fn fit(
    nodes: &[Node],
    places: &[Place],
    (size, margin): (Vec2, f32),
    circles: bool,
    whole: bool,
    turn: f32,
) -> (Vec2, f32) {
    let spin = egui::emath::Rot2::from_angle(turn);
    let mut bounds = Rect::NOTHING;
    for (index, (node, place)) in nodes.iter().zip(places).enumerate() {
        let framed_inside = circles
            && index == 0
            && node.kind == Kind::Library
            && node.children.iter().any(|child| nodes[*child].focus);
        if whole || (node.focus && !framed_inside) {
            bounds = bounds.union(Rect::from_center_size(
                (spin * place.at).to_pos2(),
                Vec2::splat(place.radius * 2.0),
            ));
        }
    }
    if !bounds.is_positive() {
        return if whole || nodes.is_empty() {
            (Vec2::ZERO, 1.0)
        } else {
            fit(nodes, places, (size, margin), circles, true, turn)
        };
    }
    let room = (size - Vec2::splat(margin)).max(Vec2::splat(40.0));
    // Circles keep their contents small, so a small folder takes more zoom.
    let most = if circles { 8.0 } else { 4.0 };
    let zoom = (room.x / bounds.width())
        .min(room.y / (bounds.height() + 16.0))
        .clamp(0.05, most);
    (-bounds.center().to_vec2() * zoom, zoom)
}

/// The map's search box, with `search`, and its view choices, with
/// `choices`. With the choices, the slot kept for the turn indicator at the
/// right-hand end of their bar, which the map paints once it knows what it
/// turns about.
fn toolbar(
    app: &mut App,
    ui: &mut egui::Ui,
    side: bool,
    search: bool,
    choices: bool,
) -> Option<Rect> {
    let palette = app.palette;
    let locale = app.locale;
    let home = app.settings.home;
    if search && home.map_search {
        let width = if side {
            ui.available_width() - 4.0
        } else {
            ui.available_width().min(360.0)
        };
        super::widgets::search_field(
            ui,
            &palette,
            locale,
            egui::Id::new(("map-search", side)),
            &mut app.library.filter,
            &gettext(locale, "Search in Your Library"),
            width,
        );
        ui.add_space(6.0);
    }
    if !choices {
        return None;
    }
    // The bar keeps room at its right-hand end for the turn indicator, the
    // height of one of its buttons, level with its first line.
    let slot_size = turn_indicator_size(ui);
    let mut slot = None;
    ui.horizontal_top(|ui| {
        let width = (ui.available_width() - slot_size.x - 10.0).max(0.0);
        ui.allocate_ui_with_layout(
            vec2(width, 0.0),
            egui::Layout::left_to_right(egui::Align::Center).with_main_wrap(true),
            |ui| choices_bar(app, ui, side),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Min), |ui| {
            slot = Some(ui.allocate_exact_size(slot_size, Sense::hover()).0);
        });
    });
    slot
}

/// The map's view choices: its layout, and what to do with what lies
/// outside an open folder or the Library's filters, wrapped onto more
/// lines where they need them. In the sidebar the layout is chosen with
/// the Library's other views, in its header.
fn choices_bar(app: &mut App, ui: &mut egui::Ui, side: bool) {
    let palette = app.palette;
    let locale = app.locale;
    let home = app.settings.home;
    // Translators: Home map layout: a round tree, each level of folders a ring further out.
    let tree = gettext(locale, "Tree");
    // Translators: Home map layout: each folder a circle around what it holds.
    let circles = gettext(locale, "Circles");
    // Translators: Home map layout: the playlists placed by the songs they share, related ones joined and closer.
    let relations = gettext(locale, "Relations");
    // Translators: Home map toggle: make each playlist, album or folder as large as the time listened to it.
    let by_listening = gettext(locale, "Time listened");
    // Translators: Home map: what to do with the rest of the Library while a folder is open.
    let open_folder = gettext(locale, "Open folder:");
    // Translators: Home map: what to do with what the Library's filters (Playlists, Albums, By You, search) leave out.
    let filters = gettext(locale, "Filters:");
    // Translators: Home map: keep the rest further out and zoom in on the open folder, or on what the Library's filters list.
    let zoom = gettext(locale, "Zoom in");
    // Translators: Home map: show only what is selected, the open folder or what the Library's filters list, and leave the rest out.
    let only = gettext(locale, "Only selected");
    // The choices show their icons and names on one line, and their icons
    // alone where the names would wrap. The group labels keep their words:
    // they tell the two pairs of choices apart.
    let caption = |text: &str| {
        ui.painter()
            .layout_no_wrap(text.to_owned(), theme::regular(12.5), palette.dim)
            .size()
            .x
    };
    let named = |label: &str| theme::soft_button_width(ui, label) + 21.0;
    let layouts = if side {
        0.0
    } else {
        named(&tree) + named(&circles) + named(&relations) + 3.0 * 6.0 + 10.0
    };
    let words = layouts
        + named(&by_listening)
        + caption(&open_folder)
        + caption(&filters)
        + 2.0 * (named(&zoom) + named(&only))
        + 6.0 * 6.0
        + 2.0 * 10.0;
    let icons = words > ui.available_width();
    let choice = |ui: &mut egui::Ui, icon: Icon, label: &str, selected: bool| {
        let response = if icons {
            theme::soft_icon_button(ui, &palette, icon, label, selected)
        } else {
            theme::soft_button(ui, &palette, Some(icon), label, selected)
        };
        response.widget_info(|| {
            egui::WidgetInfo::selected(egui::WidgetType::RadioButton, true, selected, label)
        });
        response.clicked() && !selected
    };
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
        if !side {
            let layout = app.map_layout(false);
            if choice(ui, Icon::MapTree, &tree, layout == MapLayout::Tree) {
                app.actions.push(Action::SetMapLayout {
                    layout: MapLayout::Tree,
                    side: false,
                });
            }
            if choice(ui, Icon::MapCircles, &circles, layout == MapLayout::Circles) {
                app.actions.push(Action::SetMapLayout {
                    layout: MapLayout::Circles,
                    side: false,
                });
            }
            if choice(ui, Icon::Network, &relations, layout == MapLayout::Graph) {
                app.actions.push(Action::SetMapLayout {
                    layout: MapLayout::Graph,
                    side: false,
                });
            }
            ui.add_space(10.0);
            if app.settings.search_log_button {
                search_log_button(app, ui, icons);
                ui.add_space(10.0);
            }
            // The tree lays what folders hold out in the Library's order.
            if layout == MapLayout::Tree && home.map_leaves != crate::settings::MapLeaves::Clump {
                super::sidebar::sort_choice(app, ui, icons);
                ui.add_space(10.0);
            }
        }
        let response = if icons {
            theme::soft_icon_button(
                ui,
                &palette,
                Icon::Headphones,
                &by_listening,
                home.map_listening,
            )
        } else {
            theme::soft_button(
                ui,
                &palette,
                Some(Icon::Headphones),
                &by_listening,
                home.map_listening,
            )
        };
        response.widget_info(|| {
            egui::WidgetInfo::selected(
                egui::WidgetType::Checkbox,
                true,
                home.map_listening,
                by_listening.as_ref(),
            )
        });
        if response.clicked() {
            app.actions
                .push(Action::SetMapListening(!home.map_listening));
        }
        ui.add_space(10.0);
        theme::text(ui, &*open_folder, theme::regular(12.5), palette.dim);
        if choice(ui, Icon::ZoomIn, &zoom, home.map_folder == MapFocus::Zoom) {
            app.actions.push(Action::SetMapFocus {
                folder: true,
                focus: MapFocus::Zoom,
            });
        }
        if choice(ui, Icon::Focus, &only, home.map_folder == MapFocus::Only) {
            app.actions.push(Action::SetMapFocus {
                folder: true,
                focus: MapFocus::Only,
            });
        }
        ui.add_space(10.0);
        theme::text(ui, &*filters, theme::regular(12.5), palette.dim);
        if choice(ui, Icon::ZoomIn, &zoom, home.map_filters == MapFocus::Zoom) {
            app.actions.push(Action::SetMapFocus {
                folder: false,
                focus: MapFocus::Zoom,
            });
        }
        if choice(ui, Icon::Focus, &only, home.map_filters == MapFocus::Only) {
            app.actions.push(Action::SetMapFocus {
                folder: false,
                focus: MapFocus::Only,
            });
        }
    });
}

/// The button that opens the search log, its name beside its icon unless
/// `icons` leaves room for the icon alone.
pub(super) fn search_log_button(app: &mut App, ui: &mut egui::Ui, icons: bool) {
    let palette = app.palette;
    let label = gettext(app.locale, "Search log");
    let response = if icons {
        theme::soft_icon_button(ui, &palette, Icon::Clock, &label, false)
    } else {
        theme::soft_button(ui, &palette, Some(Icon::Clock), &label, false)
    };
    if response.clicked() {
        app.actions
            .push(Action::ShowDialog(crate::model::Dialog::SearchLog {
                open: None,
                clearing: false,
            }));
    }
}

/// The map on Home, filling what is left of the page.
pub fn show(app: &mut App, ui: &mut egui::Ui) {
    draw(app, ui, false);
}

/// The map in the sidebar, in place of the Library's rows, filling the
/// rest of it; what a click opens shows beside it.
pub fn sidebar(app: &mut App, ui: &mut egui::Ui) {
    draw(app, ui, true);
}

/// What a playlist or folder dragged on the map would become.
pub(super) struct Landing {
    /// The node it would join.
    to: String,
    pub(super) edit: crate::folders::FolderEdit,
    /// Where it is and where it would go, as `Folder\Name → Folder\Name`.
    text: String,
}

/// The Library's row a node stands for, where it can move: a folder, or a
/// playlist in Spotify's tree, or anything at all in Sirensong custom
/// order (`custom`).
fn row_of(node: &Node, custom: bool) -> Option<crate::folders::Row> {
    match &node.kind {
        Kind::Folder(id) if !id.is_empty() => Some(crate::folders::Row::Folder(id.clone())),
        Kind::Item(_) if custom => node
            .entry
            .as_ref()
            .map(|entry| crate::folders::Row::Playlist(entry.ordering_key().to_string())),
        Kind::Item(Page::Playlist(_)) => node
            .entry
            .as_ref()
            .map(|entry| crate::folders::Row::Playlist(entry.uri().to_string())),
        _ => None,
    }
}

/// A folder's name, or the Library for none.
fn folder_called(app: &App, id: Option<&str>) -> String {
    let Some(id) = id else {
        return gettext(app.locale, "Library").into_owned();
    };
    app.shown_tree()
        .iter()
        .find_map(|row| match row {
            crate::player::RootlistEntry::FolderStart { id: found, name } if found == id => {
                Some(name.clone())
            }
            _ => None,
        })
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| gettext(app.locale, "Folder").into_owned())
}

/// Where `row` would land dropped on `node`: into a folder, beside a
/// playlist (in Sirensong custom order, anything) in its folder, or at the
/// top of the Library, in the tree the Library shows. `None` where it
/// cannot go, or would stay where it is.
pub(super) fn landing(
    app: &App,
    node: &Node,
    row: &crate::folders::Row,
    name: &str,
) -> Option<Landing> {
    use crate::folders::{FolderEdit, Place as Spot, Row};
    let custom = super::sidebar::custom_order_shown(app);
    let tree = app.shown_tree();
    let place = match &node.kind {
        Kind::Library | Kind::Group(LibraryShelf::Playlists) => Spot::Start,
        Kind::Folder(id) if !id.is_empty() => Spot::InFolder(id.clone()),
        Kind::Item(_) if custom => Spot::Before(Row::Playlist(
            node.entry.as_ref()?.ordering_key().to_string(),
        )),
        Kind::Item(Page::Playlist(_)) => {
            Spot::Before(Row::Playlist(node.entry.as_ref()?.uri().to_string()))
        }
        _ => return None,
    };
    let edit = match row {
        Row::Playlist(uri) => FolderEdit::MovePlaylist {
            uri: uri.clone(),
            place: place.clone(),
        },
        Row::Folder(id) => FolderEdit::MoveFolder {
            id: id.clone(),
            place: place.clone(),
        },
    };
    crate::folders::apply(tree, &edit).ok()?;
    let from = crate::folders::parent(tree, row);
    let into = match &place {
        Spot::InFolder(id) => Some(id.clone()),
        Spot::Before(beside) => crate::folders::parent(tree, beside),
        _ => None,
    };
    // Let go inside the folder it is in already, as in Circles, where the
    // folder's circle is all round it, it stays where it is.
    if matches!(place, Spot::InFolder(_) | Spot::Start) && into == from {
        return None;
    }
    Some(Landing {
        to: node.key.clone(),
        edit,
        text: format!(
            "{}\\{name}  \u{2192}  {}\\{name}",
            folder_called(app, from.as_deref()),
            folder_called(app, into.as_deref()),
        ),
    })
}

/// The map, filling what is left of the page, or of the sidebar.
/// The map in a picker window: `layout`, every node in view, those
/// `eligible` allows picked with a click and the rest dimmed, and those
/// whose name holds `query` marked.
pub(crate) struct Pick<'a> {
    pub layout: MapLayout,
    pub eligible: &'a dyn Fn(&Kind) -> bool,
    pub query: &'a str,
}

/// The map drawn for picking in `ui`: what a click picked, if anything.
/// Nothing on it opens, moves or takes songs; its view is its own.
pub(crate) fn pick(app: &mut App, ui: &mut egui::Ui, pick: Pick<'_>) -> Option<Kind> {
    draw_map(app, ui, false, Some(pick))
}

fn draw(app: &mut App, ui: &mut egui::Ui, side: bool) {
    draw_map(app, ui, side, None);
}

fn draw_map(app: &mut App, ui: &mut egui::Ui, side: bool, pick: Option<Pick<'_>>) -> Option<Kind> {
    let palette = app.palette;
    let locale = app.locale;
    let picking = pick.is_some();
    // Paint mode in the Library this map stands in (round 172): a press on
    // a folder, its band or a playlist paints it, and moves or opens
    // nothing.
    let painting = side && !picking && app.painting().is_some();
    let mut picked: Option<Kind> = None;
    // In the sidebar the map's choices sit under it, out of the way of the
    // Library's own controls above; on Home, above it with the search box.
    // A picker has its own search box and choices around the map.
    let mut bar_slot = None;
    if !picking {
        bar_slot = toolbar(app, ui, side, true, !side);
        ui.add_space(4.0);
    }
    if !side && !picking {
        theme::text(
            ui,
            if cfg!(target_os = "android") {
                gettext(
                    locale,
                    // Translators: Help under the playlist map, on a phone.
                    "Pinch to zoom, twist with two fingers to turn, drag the background to pan, double-tap for everything. Tap to open, touch and hold for more, drag playlists, folders or songs to where they go.",
                )
            } else {
                gettext(
                    locale,
                    "Scroll to zoom, scroll with Shift or Ctrl held to turn (with Alt, about the pointer), drag the background to pan, double-click for everything. Click to open, right-click for more, drag playlists, folders or songs to where they go.",
                )
            },
            theme::regular(12.5),
            palette.dim,
        );
    }
    ui.add_space(6.0);
    // The page's view less what stands above the map, which scrolling
    // does not change; in the sidebar, the rest of it.
    let choices_id = egui::Id::new("sidebar-map-choices-height");
    let height = if picking {
        ui.available_height().max(200.0)
    } else if side {
        // Room under the map for its choices, as tall as they last drew.
        let below = ui
            .data(|data| data.get_temp::<f32>(choices_id))
            .unwrap_or(36.0)
            + 6.0;
        let room = ui.available_height() - 4.0 - below;
        // While a pane paints, its bar takes a row of its own: the map
        // gives way to it rather than run under it.
        room.max(if painting { 48.0 } else { 160.0 })
    } else {
        let above = ui.cursor().top() - ui.max_rect().top();
        // The relation graph's own choices sit under it.
        let below = if app.map_layout(false) == MapLayout::Graph {
            RELATION_BAR
        } else {
            0.0
        };
        (ui.clip_rect().height() - above - 24.0 - below).max(360.0)
    };
    let (rect, background) =
        ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::click_and_drag());
    if side && !picking && cfg!(any(test, feature = "demo")) {
        let pane = app.drawing_middle_library();
        ui.data_mut(|data| data.insert_temp(egui::Id::new(("side-map-rect", pane)), rect));
    }
    // The map pans every way, sideways too.
    crate::ui::phone::panes::keeps_sideways(ui.ctx(), rect);
    ui.painter()
        .rect_filled(rect, egui::CornerRadius::same(10), palette.panel);

    let layout = pick
        .as_ref()
        .map_or_else(|| app.map_layout(side), |pick| pick.layout);
    let circles = layout == MapLayout::Circles;
    let tree = layout == MapLayout::Tree;
    let relating = layout == MapLayout::Graph;
    // A picker shows the whole Library in view, and marks what its own
    // search finds rather than the Library's.
    let whole = |mut nodes: Vec<Node>| {
        if let Some(pick) = &pick {
            let needle = pick.query.trim().to_lowercase();
            for node in &mut nodes {
                node.focus = true;
                node.away = false;
                node.matched = !needle.is_empty() && node.name.to_lowercase().contains(&needle);
            }
        }
        nodes
    };
    let nodes = if relating {
        relation_nodes(whole(graph(app, side)))
    } else if app.settings.home.map_bigger_near_centre {
        grow_near_centre(
            whole(graph(app, side)),
            !circles && !app.settings.home.map_listening,
        )
    } else {
        whole(graph(app, side))
    };
    // The relation graph reads the songs of what it shows, a page at a
    // time, until it has them all.
    let wanted: Vec<(String, u32)> = if relating {
        nodes
            .iter()
            .filter_map(|node| match &node.kind {
                Kind::Item(Page::Playlist(id)) => Some((id.clone(), node.songs.unwrap_or(0))),
                _ => None,
            })
            .collect()
    } else {
        Vec::new()
    };
    if relating
        && app.relation_songs.asked.is_none()
        && wanted.iter().any(|(id, total)| {
            !app.relation_songs.failed.contains(id)
                && app
                    .relation_songs
                    .songs
                    .get(id)
                    .is_none_or(|(read_at, _)| read_at != total)
        })
    {
        let (playlists, requests) = app.relation_songs.cost(&wanted);
        if app.relations_read_allowed
            || !app.settings.ask_before_heavy_reads
            || requests < HEAVY_READ
        {
            app.actions.push(Action::WantRelationSongs(wanted.clone()));
        } else if !app.relations_read_declined && app.dialog.is_none() {
            app.actions.push(Action::AskHeavyRead {
                read: crate::model::HeavyRead::Relations(wanted.clone()),
                playlists,
                requests,
            });
        }
    }
    let mut state = std::mem::take(if picking {
        &mut app.picker_map
    } else if side {
        &mut app.sidebar_map
    } else {
        &mut app.playlist_map
    });
    // Far enough out that a view fitted to the focus never shows it, in
    // the corners either: past the view's half-diagonal.
    let short = (rect.width().min(rect.height()) - 56.0).max(40.0);
    let outside = (rect.width().hypot(rect.height()) / short * 1.15 * 10.0).round() / 10.0;
    let home = app.settings.home;
    let how = Arrange {
        leaves: home.map_leaves,
        loose: home.map_loose_branch,
        near: home.map_loose_near,
    };
    let mut shape = shape_of(&nodes, layout, outside);
    if tree {
        use std::hash::{Hash, Hasher};
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        shape.hash(&mut hasher);
        how.hash(&mut hasher);
        shape = hasher.finish();
    }
    if relating {
        use std::hash::{Hash, Hasher};
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        shape.hash(&mut hasher);
        app.relation_songs.read_count(&wanted).hash(&mut hasher);
        app.settings.home.map_relation.hash(&mut hasher);
        shape = hasher.finish();
    }
    let reshaped = state.cache.as_ref().is_none_or(|(held, _)| *held != shape);
    if reshaped {
        let places = if circles {
            nested(&nodes, outside)
        } else if relating {
            let (places, edges) =
                relation_places(&nodes, &app.relation_songs, app.settings.home.map_relation);
            state.edges = edges;
            places
        } else {
            let (places, spokes) = arrange(&nodes, outside, how);
            state.spokes = spokes;
            places
        };
        if !tree {
            state.spokes.clear();
        }
        state.cache = Some((shape, places));
    }
    let base = state
        .cache
        .as_ref()
        .map(|(_, places)| places.clone())
        .unwrap_or_default();

    // The view fits the focus whenever it changes, and on a double-click.
    let focus = if picking {
        // A picker fits the whole map once, and again for each layout.
        layout as u64
    } else {
        focus_of(app, side)
    };
    let first = state.camera.zoom == 0.0;
    if state.fitted != Some(focus) {
        state.fitted = Some(focus);
        state.camera.auto = true;
        state.whole = false;
    }
    // A double-click switches between everything and the focus; after the
    // view was moved by hand, the first one fits it again as it was.
    // In paint mode a second quick press on a band paints it back.
    if background.double_clicked() && !painting {
        if state.camera.auto {
            state.whole = !state.whole;
        }
        state.camera.auto = true;
    }
    let dt = ui.input(|input| input.stable_dt).clamp(1.0 / 240.0, 0.1);
    let ease = 1.0 - (-dt * 11.0).exp();
    let mut moving = false;
    if state.camera.auto {
        let home = &app.settings.home;
        let banded = home.map_folder_bands && (home.map_folder_backgrounds || home.map_loose_box);
        let margin = if tree && banded && home.map_folder_fit {
            VIEW_ROOM_FITTED
        } else {
            VIEW_ROOM
        };
        let (pan, zoom) = fit(
            &nodes,
            &base,
            (rect.size(), margin),
            circles,
            state.whole,
            state.camera.turn,
        );
        if first {
            state.camera.pan = pan;
            state.camera.zoom = zoom;
        } else {
            let log = state.camera.zoom.ln() + (zoom.ln() - state.camera.zoom.ln()) * ease;
            state.camera.zoom = log.exp();
            state.camera.pan += (pan - state.camera.pan) * ease;
            moving |= (pan - state.camera.pan).length() > 0.5
                || (zoom / state.camera.zoom - 1.0).abs() > 0.002;
        }
    }

    // Alt chooses what the map turns about: pressed over the map it
    // switches between the centre node and the pointer, or, with Hold Alt
    // chosen, it does so only while held. The choice is the session's, for
    // both maps.
    let home = app.settings.home;
    let (alt_now, over_map) = (
        ui.input(|input| input.modifiers.alt),
        ui.rect_contains_pointer(rect),
    );
    let alt_was_id = egui::Id::new("map-turn-alt-was-down");
    let alt_toggled_id = egui::Id::new("map-turn-alt-toggled");
    let alt_was = ui
        .data(|data| data.get_temp::<bool>(alt_was_id))
        .unwrap_or(false);
    ui.data_mut(|data| data.insert_temp(alt_was_id, alt_now));
    if !home.map_alt_hold && alt_now && !alt_was && over_map {
        let toggled = ui
            .data(|data| data.get_temp::<bool>(alt_toggled_id))
            .unwrap_or(false);
        ui.data_mut(|data| data.insert_temp(alt_toggled_id, !toggled));
    }
    let alt_on = if home.map_alt_hold {
        alt_now
    } else {
        ui.data(|data| data.get_temp::<bool>(alt_toggled_id))
            .unwrap_or(false)
    };
    let about_pointer = alt_on != home.map_turn_at_pointer;

    // Zoom about the pointer with the wheel or a pinch, here and not the
    // page. With Shift or Ctrl held the wheel turns the map instead, as a
    // trackpad's two-finger twist does: about the centre node, or about
    // the pointer as Alt chooses.
    if let Some(pointer) = ui
        .ctx()
        .pointer_hover_pos()
        .filter(|_| ui.rect_contains_pointer(rect))
    {
        let line = ui
            .ctx()
            .options(|options| options.input_options.line_scroll_speed);
        let (scroll, pinch, held, twist, turning, plain_wheel) = ui.input(|input| {
            (
                input.smooth_scroll_delta.y,
                pinch_only(input),
                turns_with(input.modifiers),
                input.rotation_delta(),
                turning_scroll(input, line, rect.height(), home.map_turn_reversed),
                input.events.iter().any(|event| {
                    matches!(event, egui::Event::MouseWheel { modifiers, .. } if !turns_with(*modifiers))
                }),
            )
        });
        if turning.abs() > f32::EPSILON {
            state.camera.turning = true;
        } else if plain_wheel {
            state.camera.turning = false;
        }
        let held = held || state.camera.turning;
        let from_centre = pointer - rect.center();
        // The centre node: the root, where it is on screen now.
        let root = nodes
            .first()
            .and_then(|node| state.drawn.get(&node.key))
            .map_or(Vec2::ZERO, |drawn| drawn.at);
        let pivot = if about_pointer {
            from_centre
        } else {
            state.camera.pan
                + egui::emath::Rot2::from_angle(state.camera.turn) * (root * state.camera.zoom)
        };
        // A twist follows the fingers as they move; the wheel's turn is
        // owed and eased in below.
        if twist.abs() > f32::EPSILON {
            turn_about(&mut state.camera, pivot, twist);
        }
        if turning.abs() > f32::EPSILON {
            state.camera.owed += turning * TURN_PER_POINT;
            state.camera.pivot = pivot;
            state.camera.auto = false;
        }
        // A wheel that turns only turns: its smoothed tail must not zoom
        // or scroll the page after the turn.
        let factor = if held {
            pinch
        } else {
            pinch * (scroll * 0.0025).exp()
        };
        if (factor - 1.0).abs() > f32::EPSILON {
            let zoom = (state.camera.zoom * factor).clamp(0.03, 12.0);
            state.camera.pan =
                from_centre - (from_centre - state.camera.pan) * (zoom / state.camera.zoom);
            state.camera.zoom = zoom;
            state.camera.auto = false;
        }
        if held || (factor - 1.0).abs() > f32::EPSILON {
            ui.input_mut(|input| input.smooth_scroll_delta = Vec2::ZERO);
        }
    }
    // The wheel's owed turn, eased in: most of it in the first tenth of a
    // second, all of it soon after, so a notch glides at about the speed
    // it jumped before.
    if state.camera.owed != 0.0 {
        let step = if state.camera.owed.abs() < 0.0005 {
            state.camera.owed
        } else {
            state.camera.owed * (1.0 - (-dt * TURN_EASE).exp())
        };
        let pivot = state.camera.pivot;
        turn_about(&mut state.camera, pivot, step);
        state.camera.owed -= step;
        moving = true;
    }
    if background.dragged() {
        state.camera.pan += background.drag_delta();
        state.camera.auto = false;
    }
    let zoom = state.camera.zoom;
    let pan = state.camera.pan;
    // The turn moves where things are, never how they read: every map
    // point goes through `screen`, and names are laid out upright beside
    // the turned point.
    let spin = egui::emath::Rot2::from_angle(state.camera.turn);

    // Where each node is headed: its place, or, beside the one the pointer
    // is on, out of its way.
    let mut goal = base.clone();
    let hovered = state
        .hovered
        .as_ref()
        .and_then(|key| nodes.iter().position(|node| &node.key == key));
    if let Some(hovered) = hovered
        && !(circles && nodes[hovered].container())
    {
        let grown = (base[hovered].radius * 1.6).max(GROWN / zoom);
        make_room(&mut goal, &nodes, hovered, grown, circles);
    }

    // Ease everything toward its goal; what is new grows out of its
    // parent, and what is gone shrinks back into it.
    let mut present: HashSet<&str> = HashSet::with_capacity(nodes.len());
    for (index, node) in nodes.iter().enumerate() {
        present.insert(node.key.as_str());
        let parent = node.parent.map(|parent| nodes[parent].key.clone());
        let from = parent
            .as_ref()
            .and_then(|key| state.drawn.get(key))
            .map_or(goal[index].at, |drawn| drawn.at);
        let fresh = !state.drawn.contains_key(&node.key);
        let drawn = state
            .drawn
            .entry(node.key.clone())
            .or_insert_with(|| Drawn {
                at: from,
                radius: 0.0,
                shown: 0.0,
                here: true,
                elbow: 0.0,
                node: node.clone(),
                parent: parent.clone(),
            });
        let target = goal[index];
        drawn.elbow = target.elbow;
        drawn.at += (target.at - drawn.at) * ease;
        drawn.radius += (target.radius - drawn.radius) * ease;
        drawn.shown += (1.0 - drawn.shown) * ease;
        moving |= (target.at - drawn.at).length() * zoom > 0.3
            || (target.radius - drawn.radius).abs() * zoom > 0.3
            || drawn.shown < 0.99;
        drawn.here = true;
        if reshaped && !fresh {
            drawn.node = node.clone();
            drawn.parent = parent;
        }
    }
    let gone: Vec<String> = state
        .drawn
        .keys()
        .filter(|key| !present.contains(key.as_str()))
        .cloned()
        .collect();
    for key in gone {
        let into = state
            .drawn
            .get(&key)
            .and_then(|drawn| drawn.parent.clone())
            .and_then(|parent| state.drawn.get(&parent))
            .map(|parent| parent.at);
        let Some(drawn) = state.drawn.get_mut(&key) else {
            continue;
        };
        drawn.here = false;
        if let Some(into) = into {
            drawn.at += (into - drawn.at) * ease;
        }
        drawn.radius -= drawn.radius * ease;
        drawn.shown -= drawn.shown * ease;
        if drawn.shown < 0.02 {
            state.drawn.remove(&key);
        } else {
            moving = true;
        }
    }

    let screen = |at: Vec2| rect.center() + pan + spin * (at * zoom);
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(rect));
    child.set_clip_rect(rect.intersect(ui.clip_rect()));
    let deepest = nodes
        .iter()
        .map(|node| node.depth)
        .max()
        .unwrap_or(0)
        .min(6);
    // What is here is drawn as the Library has it now, what has left as it
    // was last.
    let order: Vec<(&Drawn, &Node)> = {
        let mut order: Vec<(&Drawn, &Node)> = nodes
            .iter()
            .filter_map(|node| Some((state.drawn.get(&node.key)?, node)))
            .collect();
        order.extend(
            state
                .drawn
                .values()
                .filter(|drawn| !drawn.here)
                .map(|drawn| (drawn, &drawn.node)),
        );
        order
    };
    let root_at = order.first().map_or(Vec2::ZERO, |(drawn, _)| drawn.at);

    // The relation graph's edges: a line for each related pair, stronger
    // and thicker the more they share.
    if relating {
        for &(i, j, weight) in &state.edges {
            let (Some(a), Some(b)) = (
                nodes.get(i).and_then(|node| state.drawn.get(&node.key)),
                nodes.get(j).and_then(|node| state.drawn.get(&node.key)),
            ) else {
                continue;
            };
            let presence = a.shown.min(b.shown);
            let colour = palette
                .secondary
                .gamma_multiply((0.15 + 0.55 * weight) * presence);
            child.painter().line_segment(
                [screen(a.at), screen(b.at)],
                Stroke::new(0.6 + 2.2 * weight, colour),
            );
        }
    }
    // Folders in their colours: in the tree, each folder's band, from just
    // inside it out to the edge of the map, across the angles what it holds
    // takes round the root, the deeper over the shallower, like the rings
    // of a colour wheel; in circles, the folder's own circle.
    let bands = app.settings.home.map_folder_bands && !relating;
    let colour_of = |node: &Node| tint_colour(node.tint, &palette).filter(|_| bands);
    // Folders' pictures (round 182), by folder id.
    let pictures = app.folder_pictures.uris();
    let mut folder_bands: Vec<Band> = Vec::new();
    let hub = screen(root_at);
    let edge = [
        rect.left_top(),
        rect.right_top(),
        rect.left_bottom(),
        rect.right_bottom(),
    ]
    .iter()
    .map(|corner| (*corner - hub).length())
    .fold(0.0, f32::max)
        + 8.0;
    // Where each node ends, from the root out, with its name and all it
    // holds: where a band ends that ends with its folder. A name counts
    // more and more as its node nears the size it shows at, so a band does
    // not jump as the map is zoomed.
    let fitted = app.settings.home.map_folder_fit;
    let node_shape = app.settings.home.map_node_shape;
    let boxed = app.settings.home.map_loose_box;
    let mut ends = vec![0.0f32; nodes.len()];
    if tree && bands && fitted {
        for (index, node) in nodes.iter().enumerate().rev() {
            let Some(drawn) = state.drawn.get(&node.key) else {
                continue;
            };
            let centre = screen(drawn.at);
            let radius = drawn.radius * zoom;
            let own = (centre - hub).length() + radius + 4.0;
            let named = if node.matched || node.holds() {
                1.0
            } else if node.focus {
                ((radius - 6.0) / 3.0).clamp(0.0, 1.0)
            } else {
                0.0
            };
            let mut end = own;
            if named > 0.0 {
                let from = drawn
                    .parent
                    .as_ref()
                    .and_then(|key| state.drawn.get(key))
                    .map_or(root_at, |parent| parent.at);
                let outward = (spin * (drawn.at - from)).normalized();
                let (at, align) = name_place(
                    centre,
                    radius,
                    node_shape != crate::settings::MapNodeShape::Circle,
                    (!node.holds() && outward.is_finite()).then_some(outward),
                );
                let name = child.painter().layout_no_wrap(
                    node.name.chars().take(24).collect(),
                    theme::regular(11.5),
                    palette.secondary,
                );
                let place = align.anchor_size(at, name.size());
                let far = [
                    place.left_top(),
                    place.right_top(),
                    place.left_bottom(),
                    place.right_bottom(),
                ]
                .iter()
                .map(|corner| (*corner - hub).length())
                .fold(own, f32::max);
                end = own + (far - own) * named;
            }
            for held in &node.children {
                end = end.max(ends.get(*held).copied().unwrap_or(0.0) + BAND_ROOM);
            }
            ends[index] = end;
        }
    }
    // Each folder's wedge, from just inside it out across the angles all
    // it holds takes: its band, and what the box beside it lines up with.
    let mut wedges: Vec<(usize, Wedge)> = Vec::new();
    if tree && bands && (app.settings.home.map_folder_backgrounds || boxed) {
        for (index, node) in nodes.iter().enumerate() {
            let (Kind::Folder(_) | Kind::Group(_), Some(_), Some(drawn), false) = (
                &node.kind,
                colour_of(node),
                state.drawn.get(&node.key),
                node.away || node.depth == 0,
            ) else {
                continue;
            };
            let mut inside = Vec::new();
            let mut held = node.children.clone();
            while let Some(index) = held.pop() {
                let Some(node) = nodes.get(index) else {
                    continue;
                };
                held.extend(node.children.iter().copied());
                if let Some(drawn) = state.drawn.get(&node.key) {
                    inside.push((screen(drawn.at) - hub, drawn.radius * zoom + 4.0));
                }
            }
            let own = (screen(drawn.at) - hub, drawn.radius * zoom + 4.0);
            let mut wedge = folder_wedge(own, &inside);
            wedge.outer = if fitted {
                ends[index]
            } else {
                edge.max(own.0.length() + own.1)
            };
            wedges.push((index, wedge));
        }
    }
    if tree && bands && app.settings.home.map_folder_backgrounds {
        for (index, wedge) in &wedges {
            let node = &nodes[*index];
            let (Some(colour), Some(drawn)) = (colour_of(node), state.drawn.get(&node.key)) else {
                continue;
            };
            let presence = if node.focus { 1.0 } else { 0.35 };
            let band = Band {
                folder: match &node.kind {
                    Kind::Folder(id) => id.clone(),
                    _ => String::new(),
                },
                hub,
                inner: wedge.inner,
                outer: wedge.outer,
                from: wedge.from,
                to: wedge.to,
            };
            child.painter().add(band_shape(
                hub,
                band.inner,
                band.outer,
                band.from,
                band.to,
                swatch(&palette, colour, presence).gamma_multiply(drawn.shown),
            ));
            child.painter().add(egui::Shape::line(
                band_edges(hub, band.inner, band.outer, band.from, band.to, fitted),
                Stroke::new(2.0, palette.panel.gamma_multiply(drawn.shown)),
            ));
            folder_bands.push(band);
        }
    }
    // The box behind the branch of what lies in no folder: a wedge as the
    // folders beside it are, from the same ring, across its own slice with
    // the gaps they leave between them, white, grey or black, with its
    // edge all the way round and a name as theirs have.
    let mut box_names: Vec<(Pos2, f32)> = Vec::new();
    #[cfg(test)]
    state.boxes.clear();
    #[cfg(test)]
    {
        state.lit_slice = None;
    }
    if tree && bands && boxed {
        let spokes = state.spokes.clone();
        for (parent, _, spoke, span) in &spokes {
            let Some(parent_node) = nodes.get(*parent) else {
                continue;
            };
            let (mut held, mut shown, mut focus, mut colour) = (Vec::new(), 0.0f32, false, None);
            for index in &parent_node.children {
                let Some(inside) = nodes.get(*index) else {
                    continue;
                };
                if !inside.tint.loose() || inside.away || !inside.children.is_empty() {
                    continue;
                }
                let Some(drawn) = state.drawn.get(&inside.key) else {
                    continue;
                };
                held.push((
                    screen(drawn.at) - hub,
                    drawn.radius * zoom + 4.0,
                    ends[*index],
                ));
                shown = shown.max(drawn.shown);
                focus |= inside.focus;
                colour = tint_colour(Tint::Loose, &palette);
            }
            let Some(colour) = colour else {
                continue;
            };
            let beside: Vec<Wedge> = wedges
                .iter()
                .filter(|(index, _)| nodes[*index].parent == Some(*parent))
                .map(|(_, wedge)| *wedge)
                .collect();
            let own = screen(spoke.at + root_at) - hub;
            let mut wedge = loose_wedge(own, *span, &held, &beside);
            let outer = held
                .iter()
                .map(|(_, _, end)| end + BAND_ROOM)
                .fold(own.length(), f32::max);
            wedge.outer = if fitted { outer } else { edge.max(outer) };
            let presence = if focus { 1.0 } else { 0.35 };
            child.painter().add(band_shape(
                hub,
                wedge.inner,
                wedge.outer,
                wedge.from,
                wedge.to,
                box_fill(&palette, colour, presence).gamma_multiply(shown),
            ));
            child.painter().add(egui::Shape::closed_line(
                band_edges(hub, wedge.inner, wedge.outer, wedge.from, wedge.to, true),
                Stroke::new(2.0, colour.gamma_multiply(0.85 * presence * shown)),
            ));
            box_names.push((hub + own, presence * shown));
            #[cfg(test)]
            state.boxes.push((*parent, wedge, beside));
        }
    }

    // The tree's branches: out from the parent, round its ring, and out to
    // the child, thicker the nearer the root.
    if tree {
        for (drawn, node) in &order {
            if node.children.is_empty() {
                continue;
            }
            let Some(parent) = drawn.parent.as_ref().and_then(|key| state.drawn.get(key)) else {
                continue;
            };
            let presence = drawn.shown.min(parent.shown);
            let height = deepest.saturating_sub(node.depth.saturating_sub(1)) as f32;
            let width = (0.8 + 0.9 * height) * zoom.sqrt().clamp(0.5, 1.4);
            let colour = if node.focus {
                colour_of(node).map_or(palette.secondary.gamma_multiply(0.55), |colour| {
                    colour.gamma_multiply(0.7)
                })
            } else {
                palette.outline
            }
            .gamma_multiply(presence);
            let turn = (drawn.at - root_at).length() * drawn.elbow;
            let points = branch(parent.at - root_at, drawn.at - root_at, turn, zoom)
                .into_iter()
                .map(|at| screen(at + root_at))
                .collect();
            child
                .painter()
                .add(egui::Shape::line(points, Stroke::new(width, colour)));
        }
        // What lies loose, on a branch of its own with no node.
        for (parent, first, hub, _) in &state.spokes {
            let (Some(from), Some(node)) = (
                nodes
                    .get(*parent)
                    .and_then(|parent| state.drawn.get(&parent.key)),
                nodes.get(*first),
            ) else {
                continue;
            };
            let height = deepest.saturating_sub(node.depth.saturating_sub(1)) as f32;
            let width = (0.8 + 0.9 * height) * zoom.sqrt().clamp(0.5, 1.4);
            let colour = if node.focus {
                colour_of(node).map_or(palette.secondary.gamma_multiply(0.55), |colour| {
                    colour.gamma_multiply(0.7)
                })
            } else {
                palette.outline
            }
            .gamma_multiply(from.shown);
            let turn = hub.at.length() * hub.elbow;
            let points = branch(from.at - root_at, hub.at - root_at, turn, zoom)
                .into_iter()
                .map(|at| screen(at + root_at))
                .collect();
            child
                .painter()
                .add(egui::Shape::line(points, Stroke::new(width, colour)));
        }
    }

    // A playlist or folder being dragged: where it would land, on the
    // smallest thing under the pointer.
    // Sirensong custom order is always this computer's to arrange.
    let custom = super::sidebar::custom_order_shown(app);
    let editable = custom || app.folders_editable();
    let pointer = ui.ctx().pointer_latest_pos();
    let dragging = state
        .moving
        .as_ref()
        .and_then(|key| nodes.iter().find(|node| &node.key == key))
        .and_then(|node| Some((node, row_of(node, custom)?)));
    // Only over the map itself, where the line and the note can be seen.
    let shown = rect.intersect(ui.clip_rect());
    let dropping = dragging.as_ref().and_then(|(moved, row)| {
        let pointer = pointer.filter(|at| shown.contains(*at))?;
        let under = nodes
            .iter()
            .filter(|node| node.key != moved.key)
            .filter_map(|node| {
                let drawn = state.drawn.get(&node.key)?;
                let reach = (drawn.radius * zoom).max(6.0) + 4.0;
                (drawn.here && drawn.shown > 0.5 && pointer.distance(screen(drawn.at)) <= reach)
                    .then_some((node, drawn.radius))
            })
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(node, _)| node);
        // Off every node but anywhere in a folder's slice, it goes into
        // that folder: the innermost, where slices lie in one another. A
        // node there still wins, as before.
        let under = under.or_else(|| {
            let band = folder_bands
                .iter()
                .rev()
                .find(|band| !band.folder.is_empty() && band.contains(pointer))?;
            nodes
                .iter()
                .find(|node| matches!(&node.kind, Kind::Folder(id) if *id == band.folder))
        })?;
        landing(app, under, row, &moved.name)
    });
    // The slice of the folder it would go into lights up.
    if let Some(drop) = &dropping
        && let Some(Kind::Folder(id)) = nodes
            .iter()
            .find(|node| node.key == drop.to)
            .map(|node| &node.kind)
        && let Some(band) = folder_bands.iter().find(|band| &band.folder == id)
    {
        child.painter().add(band_shape(
            band.hub,
            band.inner,
            band.outer,
            band.from,
            band.to,
            palette.accent.gamma_multiply(0.25),
        ));
        #[cfg(test)]
        {
            state.lit_slice = Some(id.clone());
        }
    }
    let mut drag_started: Option<String> = None;

    let playing = app.playing_context_uri();
    let art = app.backend.art().clone();
    let dragging_song = egui::DragAndDrop::has_payload_of_type::<DragTrack>(ui.ctx());
    let open_folder = app.library_folder.clone();
    let mut hovered_now: Option<String> = None;
    let mut hovered_label: Option<(Pos2, String)> = None;
    // Names, the more important first: folders, then what is in focus,
    // the larger before the smaller; each with where, which way, its
    // size and its folder's colour.
    type Name = (u8, f32, Pos2, egui::Align2, String, f32, Option<Color32>);
    let mut names: Vec<Name> = Vec::new();
    for (at, presence) in box_names {
        // Translators: the name on the map's box behind the playlists that
        // are in no folder.
        let name = gettext(app.locale, "Uncategorized").into_owned();
        let (at, align) = name_place(at, 0.0, false, None);
        names.push((0, 1.0e3, at, align, name, presence, Some(palette.text)));
    }
    // Folders' circles first, so what they hold is drawn, and hovered, on
    // top of them.
    let (containers, items): (Vec<Shown>, Vec<Shown>) = order
        .iter()
        .partition(|(_, node)| circles && node.container());
    for (drawn, node) in containers.into_iter().chain(items) {
        let centre = screen(drawn.at);
        let container = circles && node.container();
        let radius = (drawn.radius * zoom).max(if container { 4.0 } else { 2.5 });
        let area = Rect::from_center_size(centre, Vec2::splat(radius * 2.0));
        // A folder's circle in Circles stays a circle: it holds the rest.
        let corner = if container {
            radius
        } else {
            node_shape.corner(radius)
        };
        if !area.intersects(rect) || drawn.shown < 0.02 {
            continue;
        }
        let can_pick = pick.as_ref().is_none_or(|pick| (pick.eligible)(&node.kind));
        let presence = drawn.shown * if node.focus && can_pick { 1.0 } else { 0.35 };
        child.set_opacity(presence);
        let painter = child.painter().clone();
        let mut label = match node.songs {
            Some(songs) => format!("{}, {}", node.name, locale.song_count(songs)),
            None => node.name.clone(),
        };
        if let Some(time) = node.listened.filter(|time| *time > 0) {
            label = format!(
                "{label}, {}",
                // Translators: How long the songs played from a playlist, album, artist, podcast or folder were listened to. {time} is a length of time, such as 2 hr 13 min.
                gettext(locale, "{time} listened")
                    .replace("{time}", &crate::util::format_total_ms(locale, time))
            );
        }
        // A folder's circle answers only on its name, leaving the space
        // inside to what it holds and to the map; anything else only on
        // its own circle, not the square around it.
        let target = if container && radius > 28.0 {
            Rect::from_center_size(
                centre - vec2(0.0, radius - 12.0),
                vec2((radius * 1.2).min(180.0), 22.0),
            )
        } else {
            area
        };
        let on_it = |at: Pos2| {
            container
                || if corner >= radius {
                    at.distance(centre) <= radius + 2.0
                } else {
                    area.expand(2.0).contains(at)
                }
        };
        // A playlist or folder can be dragged somewhere else, and in
        // Sirensong custom order anything.
        let movable = !picking && !painting && editable && row_of(node, custom).is_some();
        let sense = if movable {
            Sense::click_and_drag()
        } else {
            Sense::click()
        };
        let response = drawn.here.then(|| {
            let response = child.interact(target, child.id().with(&node.key), sense);
            response.widget_info(|| {
                egui::WidgetInfo::labeled(egui::WidgetType::Button, true, label.clone())
            });
            response
        });
        let drop_here = dragging_song
            && node.takes_songs
            && response
                .as_ref()
                .is_some_and(egui::Response::contains_pointer)
            && ui.ctx().pointer_latest_pos().is_some_and(on_it);
        let pointed = response
            .as_ref()
            .is_some_and(|response| response.hover_pos().is_some_and(on_it))
            || drop_here;
        let landing_here = dropping.as_ref().is_some_and(|drop| drop.to == node.key);
        let colour = colour_of(node);
        let picture = match &node.kind {
            Kind::Folder(id) => pictures.get(id),
            _ => None,
        };
        // In its colour, a folder in the tree is its band and its name,
        // with nothing drawn where its branches meet, unless it has a
        // picture to show there.
        let bare = tree
            && colour.is_some()
            && picture.is_none()
            && matches!(node.kind, Kind::Folder(_) | Kind::Group(_));
        // Nothing grows under a dragged playlist or folder, nor where
        // nothing is drawn.
        if pointed && !container && !bare && dragging.is_none() {
            hovered_now = Some(node.key.clone());
        }
        if container {
            let height = deepest.saturating_sub(node.depth) as f32;
            painter.circle_filled(
                centre,
                radius,
                colour.map_or(palette.surface.gamma_multiply(0.55), |colour| {
                    swatch(&palette, colour, 1.0)
                }),
            );
            // Its picture, faint, under what it holds.
            if let Some(uri) = picture {
                super::widgets::paint_picture(&painter, uri, area, radius, PICTURE_IN_CIRCLE);
            }
            painter.circle_stroke(
                centre,
                radius,
                Stroke::new(
                    (0.8 + 0.9 * height) * zoom.sqrt().clamp(0.5, 1.4),
                    if landing_here || node.matched {
                        palette.accent
                    } else if pointed {
                        palette.text
                    } else {
                        colour.map_or(palette.outline, |colour| colour.gamma_multiply(0.7))
                    },
                ),
            );
            if colour.is_some() && !node.away {
                folder_bands.push(Band {
                    folder: match &node.kind {
                        Kind::Folder(id) => id.clone(),
                        _ => String::new(),
                    },
                    hub: centre,
                    inner: 0.0,
                    outer: radius,
                    from: 0.0,
                    to: TAU,
                });
            }
            // A folder's name in the band at its top, or, where it is too
            // small for that, just below it.
            if radius > 28.0 {
                names.push((
                    0,
                    radius,
                    centre - vec2(0.0, radius - 3.0),
                    egui::Align2::CENTER_TOP,
                    node.name.chars().take(28).collect(),
                    presence,
                    colour,
                ));
            } else if radius > 8.0 {
                names.push((
                    0,
                    radius,
                    centre + vec2(0.0, radius + 3.0),
                    egui::Align2::CENTER_TOP,
                    node.name.chars().take(28).collect(),
                    presence,
                    colour,
                ));
            }
        } else {
            match &node.kind {
                Kind::Library => {
                    node_fill(&painter, centre, radius, corner, palette.accent);
                    let size = radius * 1.1;
                    Icon::Library
                        .image(palette.on_accent, size)
                        .paint_at(&child, Rect::from_center_size(centre, Vec2::splat(size)));
                }
                // Nothing, unless something is being dropped on it.
                Kind::Folder(_) | Kind::Group(_) if bare => {
                    if landing_here || drop_here {
                        node_ring(
                            &painter,
                            centre,
                            radius,
                            corner,
                            0.0,
                            Stroke::new(2.0, palette.accent),
                        );
                    }
                }
                Kind::Folder(_) | Kind::Group(_)
                    if picture.is_some_and(|uri| {
                        super::widgets::paint_picture(&painter, uri, area, corner, 1.0)
                    }) =>
                {
                    // Its picture in its shape, ringed in its colour.
                    node_ring(
                        &painter,
                        centre,
                        radius,
                        corner,
                        0.0,
                        Stroke::new(1.0, colour.unwrap_or(palette.secondary)),
                    );
                }
                Kind::Folder(_) | Kind::Group(_) => {
                    node_fill(&painter, centre, radius, corner, palette.surface_active);
                    node_ring(
                        &painter,
                        centre,
                        radius,
                        corner,
                        0.0,
                        Stroke::new(1.0, palette.secondary),
                    );
                    let icon = match &node.kind {
                        Kind::Group(LibraryShelf::Albums) => Icon::Disc,
                        Kind::Group(LibraryShelf::Artists) => Icon::Mic,
                        Kind::Group(LibraryShelf::Podcasts) => Icon::Radio,
                        Kind::Group(LibraryShelf::Playlists) => Icon::ListMusic,
                        _ => Icon::Library,
                    };
                    let size = radius * 1.1;
                    icon.image(palette.secondary, size)
                        .paint_at(&child, Rect::from_center_size(centre, Vec2::splat(size)));
                }
                Kind::Item(Page::LikedSongs) => super::sidebar::liked_cover(&child, area, corner),
                Kind::Item(Page::LocalFiles) => {
                    super::sidebar::local_files_cover(&child, &palette, area, corner);
                }
                Kind::Item(_) => super::widgets::paint_cover(
                    &child,
                    &palette,
                    node.image.as_deref(),
                    area,
                    corner,
                    if node.round { Icon::User } else { Icon::Music },
                    Some(&art),
                ),
            }
            let is_playing = match &node.kind {
                Kind::Item(Page::LikedSongs) => playing
                    .as_deref()
                    .is_some_and(|context| context.ends_with(":collection")),
                Kind::Item(_) => playing.as_deref() == Some(node.key.as_str()),
                _ => false,
            };
            // What a folder holds, ringed in its colour; what lies loose
            // where the colours start, in white or black.
            if !node.holds()
                && let Some(colour) = colour
            {
                node_ring(
                    &painter,
                    centre,
                    radius,
                    corner,
                    0.5,
                    Stroke::new(1.5, colour.gamma_multiply(0.85)),
                );
            }
            if (is_playing || pointed || landing_here || node.matched) && !bare {
                node_ring(
                    &painter,
                    centre,
                    radius,
                    corner,
                    2.0,
                    Stroke::new(
                        if node.matched { 3.0 } else { 2.0 },
                        if is_playing || drop_here || landing_here || node.matched {
                            palette.accent
                        } else {
                            palette.text
                        },
                    ),
                );
            }
            if pointed && dragging.is_none() {
                hovered_label = Some((centre + vec2(0.0, radius + 4.0), label.clone()));
            } else if (radius >= 9.0 && node.focus)
                || (node.holds() && radius >= 2.5)
                || node.matched
            {
                let from = drawn
                    .parent
                    .as_ref()
                    .and_then(|key| state.drawn.get(key))
                    .map_or(root_at, |parent| parent.at);
                // Outward on screen, so a name reads away from its branch
                // whichever way the map is turned.
                let outward = (spin * (drawn.at - from)).normalized();
                let (at, align) = name_place(
                    centre,
                    radius,
                    corner < radius,
                    (tree && !node.holds() && outward.is_finite()).then_some(outward),
                );
                let rank = if node.holds() { 0 } else { 1 };
                names.push((
                    rank,
                    radius,
                    at,
                    align,
                    node.name.chars().take(24).collect(),
                    presence,
                    colour.filter(|_| node.holds()).or_else(|| {
                        // On the box behind it, in the theme's strongest.
                        (tree && bands && boxed && node.focus && node.tint.loose())
                            .then_some(palette.text)
                    }),
                ));
            }
        }
        let Some(response) = response else {
            continue;
        };
        if movable && response.drag_started_by(egui::PointerButton::Primary) {
            drag_started = Some(node.key.clone());
        }
        if picking {
            if can_pick && response.clicked() && response.interact_pointer_pos().is_none_or(on_it) {
                picked = Some(node.kind.clone());
            }
            continue;
        }
        // The menu its row in the Library has; the Library's own makes a
        // playlist or folder.
        match &node.kind {
            Kind::Library => super::sidebar::map_menu(app, &response, None, false),
            Kind::Folder(_) | Kind::Item(_) if node.entry.is_some() => {
                super::sidebar::map_menu(app, &response, node.entry.as_ref(), false);
            }
            _ => {}
        }
        if painting {
            let key = match &node.kind {
                Kind::Folder(id) => super::item_colour::paint_key(Some(id.as_str()), ""),
                Kind::Item(_) => node
                    .entry
                    .as_ref()
                    .and_then(|entry| super::item_colour::paint_key(None, entry.uri())),
                _ => None,
            };
            if let Some(key) = key {
                super::item_colour::paint_hover(app, &response);
                if response.clicked() && response.interact_pointer_pos().is_none_or(on_it) {
                    app.actions.push(Action::PaintItem {
                        middle: app.drawing_middle_library(),
                        key,
                    });
                }
            }
            continue;
        }
        if node.takes_songs
            && let Some(track) = response.dnd_release_payload::<DragTrack>()
        {
            match &node.kind {
                Kind::Item(Page::LikedSongs) => app.actions.push(Action::SetSavedMany {
                    uris: track
                        .items
                        .iter()
                        .map(|item| item.uri().to_string())
                        .collect(),
                    saved: true,
                }),
                Kind::Item(Page::Playlist(id)) => app.actions.push(Action::AddToPlaylist {
                    playlist_id: id.clone(),
                    playlist_name: node.name.clone(),
                    items: track.items.clone(),
                }),
                _ => {}
            }
        }
        if response.clicked() && response.interact_pointer_pos().is_none_or(on_it) {
            match &node.kind {
                Kind::Item(page) => app.actions.push(Action::Open(page.clone())),
                // The open folder, the root, leads back out of it.
                Kind::Folder(id) if open_folder.as_ref() == Some(id) => {
                    app.actions
                        .push(Action::EnterLibraryFolder(crate::folders::parent(
                            app.shown_tree(),
                            &crate::folders::Row::Folder(id.clone()),
                        )));
                }
                Kind::Folder(id) if !id.is_empty() => {
                    app.actions
                        .push(Action::EnterLibraryFolder(Some(id.clone())));
                }
                Kind::Library if open_folder.is_some() => {
                    app.actions.push(Action::EnterLibraryFolder(None));
                }
                _ => {}
            }
        }
    }
    child.set_opacity(1.0);
    let painter = child.painter().clone();
    // The dragged playlist or folder follows the pointer, a dotted line to
    // where it would join, and a note of where it is and where it would go.
    if let (Some((moved, _)), Some(pointer)) = (&dragging, pointer) {
        let radius = state
            .drawn
            .get(&moved.key)
            .map_or(8.0, |drawn| (drawn.radius * zoom).clamp(6.0, 22.0));
        if let Some(drop) = &dropping
            && let Some(to) = state.drawn.get(&drop.to)
        {
            painter.extend(egui::Shape::dashed_line(
                &[screen(to.at), pointer],
                Stroke::new(2.0, palette.accent),
                6.0,
                4.0,
            ));
        }
        let corner = node_shape.corner(radius);
        node_fill(
            &painter,
            pointer,
            radius,
            corner,
            palette.surface_active.gamma_multiply(0.85),
        );
        node_ring(
            &painter,
            pointer,
            radius,
            corner,
            0.0,
            Stroke::new(2.0, palette.accent),
        );
        let text = dropping
            .as_ref()
            .map_or_else(|| moved.name.clone(), |drop| drop.text.clone());
        let galley = painter.layout_no_wrap(text, theme::medium(12.5), palette.text);
        let back = Rect::from_min_size(
            pointer + vec2(radius + 8.0, radius + 4.0),
            galley.size() + vec2(12.0, 6.0),
        );
        // Kept inside the map, flipped left where it would run out.
        let back = if back.right() > rect.right() {
            back.translate(vec2(-(back.width() + 2.0 * radius + 16.0), 0.0))
        } else {
            back
        };
        painter.rect_filled(back, egui::CornerRadius::same(6), palette.overlay);
        painter.galley(back.min + vec2(6.0, 3.0), galley, Color32::PLACEHOLDER);
        moving = true;
    }
    // A name that would cover one already placed is left out; the
    // pointer still shows it.
    names.sort_by(|a, b| a.0.cmp(&b.0).then(b.1.total_cmp(&a.1)));
    let mut taken: Vec<Rect> = Vec::new();
    for (rank, _, at, align, name, presence, colour) in names {
        let galley = painter.layout_no_wrap(
            name,
            theme::regular(11.5),
            colour.unwrap_or(palette.secondary).gamma_multiply(presence),
        );
        let place = align.anchor_size(at, galley.size());
        if taken
            .iter()
            .any(|held| held.expand2(vec2(5.0, 2.0)).intersects(place))
        {
            continue;
        }
        taken.push(place);
        // A folder's name sits on a backing, readable over what is
        // gathered round it.
        if rank == 0 {
            painter.rect_filled(
                place.expand2(vec2(4.0, 1.0)),
                egui::CornerRadius::same(5),
                palette.overlay.gamma_multiply(0.6 * presence),
            );
        }
        painter.galley(place.min, galley, Color32::PLACEHOLDER);
    }
    if let Some((at, label)) = hovered_label {
        let galley = painter.layout_no_wrap(label, theme::medium(12.5), palette.text);
        let back = Rect::from_center_size(
            at + vec2(0.0, galley.size().y / 2.0 + 3.0),
            galley.size() + vec2(12.0, 6.0),
        );
        painter.rect_filled(back, egui::CornerRadius::same(6), palette.overlay);
        painter.galley(back.min + vec2(6.0, 3.0), galley, Color32::PLACEHOLDER);
    }
    // A click on a folder's band opens it as a click on its name does,
    // once it is clear it was not the first of a double-click.
    if painting {
        // At once: in paint mode a band opens nothing, so there is no
        // double-click to wait for.
        state.band_click = None;
        let band = background
            .hover_pos()
            .or_else(|| background.interact_pointer_pos())
            .and_then(|at| {
                folder_bands
                    .iter()
                    .rev()
                    .find(|band| band.contains(at))
                    .filter(|band| !band.folder.is_empty())
            });
        if let Some(band) = band {
            super::item_colour::paint_hover(app, &background);
            if background.clicked() {
                app.actions.push(Action::PaintItem {
                    middle: app.drawing_middle_library(),
                    key: super::item_colour::folder_key(&band.folder),
                });
            }
        }
    }
    if !picking {
        let now = ui.input(|input| input.time);
        if painting || background.double_clicked() {
            state.band_click = None;
        } else if background.clicked()
            && let Some(at) = background.interact_pointer_pos()
        {
            state.band_click = folder_bands
                .iter()
                .rev()
                .find(|band| band.contains(at))
                .filter(|band| !band.folder.is_empty())
                .map(|band| (now, band.folder.clone()));
        }
        if let Some((when, folder)) = state.band_click.clone() {
            if now - when > DOUBLE_CLICK {
                state.band_click = None;
                app.actions.push(Action::EnterLibraryFolder(
                    if open_folder.as_ref() == Some(&folder) {
                        crate::folders::parent(
                            app.shown_tree(),
                            &crate::folders::Row::Folder(folder),
                        )
                    } else {
                        Some(folder)
                    },
                ));
            } else {
                ui.ctx()
                    .request_repaint_after(std::time::Duration::from_millis(60));
            }
        }
        // A right click on a folder's band opens the menu its node has, with
        // "New playlist here" (28 Dec 2026). A node on the band
        // takes its own right click first.
        if background.secondary_clicked() {
            state.band_menu = background.interact_pointer_pos().and_then(|at| {
                folder_bands
                    .iter()
                    .rev()
                    .find(|band| band.contains(at))
                    .filter(|band| !band.folder.is_empty())
                    .map(|band| band.folder.clone())
            });
        }
        if let Some(folder) = state.band_menu.clone() {
            let entry = nodes
                .iter()
                .find(|node| matches!(&node.kind, Kind::Folder(id) if *id == folder))
                .and_then(|node| node.entry.as_ref());
            if entry.is_some() {
                super::sidebar::map_menu(app, &background, entry, true);
            }
            let open =
                egui::Popup::is_id_open(ui.ctx(), egui::Popup::default_response_id(&background));
            if entry.is_none() || !open {
                state.band_menu = None;
            }
        }
    }
    if hovered_now != state.hovered {
        state.hovered = hovered_now;
        moving = true;
    }
    // Letting go of the button moves it in the Library at once, wherever
    // its own node is by then; Escape, or letting go where it cannot go,
    // leaves it where it was.
    let (escaped, released) = ui.input(|input| {
        (
            input.key_pressed(egui::Key::Escape),
            input.pointer.primary_released(),
        )
    });
    if state.moving.is_some()
        && released
        && !escaped
        && let Some(drop) = dropping
    {
        let action = super::sidebar::tree_action(app, drop.edit);
        app.actions.push(action);
    }
    if let Some(key) = drag_started {
        state.moving = Some(key);
    } else if escaped || released || ui.input(|input| !input.pointer.primary_down()) {
        state.moving = None;
    }
    if moving {
        ui.ctx().request_repaint();
    }
    let turn_id = ui.id().with(("map-turn-icon", side, picking));
    if picking {
        app.picker_map = state;
        // A picker has no bar: the indicator keeps the map's corner.
        let size = turn_indicator_size(ui);
        let corner = Rect::from_center_size(
            rect.right_bottom() - size / 2.0 - Vec2::splat(TURN_ICON_INSET),
            size,
        );
        turn_indicator(ui, &palette, locale, corner, turn_id, about_pointer);
    } else if side {
        app.sidebar_map = state;
        ui.add_space(6.0);
        // Measured by their own block: the pane's own extent counts more
        // than they take, and sizing from it crept the map a step a frame
        // (after the cover folded away, its choices slid slowly down).
        let drawn = ui
            .vertical(|ui| {
                let slot = toolbar(app, ui, side, false, true);
                if let Some(slot) = slot {
                    turn_indicator(ui, &palette, locale, slot, turn_id, about_pointer);
                }
                if relating {
                    relation_bar(app, ui, &wanted);
                }
            })
            .response
            .rect
            .height();
        ui.data_mut(|data| data.insert_temp(choices_id, drawn.max(0.0)));
    } else {
        if let Some(slot) = bar_slot {
            turn_indicator(ui, &palette, locale, slot, turn_id, about_pointer);
        }
        app.playlist_map = state;
        if relating {
            ui.add_space(6.0);
            relation_bar(app, ui, &wanted);
        }
    }
    picked
}

/// How much larger a node at the top of the Library grows, with Bigger nodes
/// near the centre, as a share of its size.
const CENTRE_GROWTH: f32 = 3.0;

/// What each level of folder further in keeps of the growth of the level
/// above it: every level grows, so the map's fixed gaps take less of it,
/// and those nearer the centre grow more.
const CENTRE_FALLOFF: f32 = 0.55;

/// How much more a folder, or a kind of item, grows than its playlists.
const BRANCH_GROWTH: f32 = 2.0;

/// How much larger the root is than the largest node on the first ring,
/// and each ring's largest than the next ring's, at least.
const LEVEL_STEP: f32 = 1.2;

/// How many times its size a node `depth` rings from the root grows.
fn ring_growth(depth: usize) -> f32 {
    1.0 + CENTRE_GROWTH * CENTRE_FALLOFF.powi(depth as i32 - 1)
}

/// How large the largest playlist of the first ring is beside that ring's
/// largest folder, and how much of that share each ring further out keeps.
const PLAYLIST_SHARE: f32 = 0.8;
const SHARE_FALLOFF: f32 = 0.8;

/// `nodes` grown by how near the centre they sit in the tree: the Library's
/// own rows by [`CENTRE_GROWTH`], each level of folder further in by
/// [`CENTRE_FALLOFF`] of the level above. Each ring's folders stay smaller
/// than the largest of the ring inside it by [`LEVEL_STEP`], and the root is
/// larger than anything on the first ring. With `by_ring`, in Tree, a
/// playlist's size comes from its ring, a share of that ring's folders
/// ([`PLAYLIST_SHARE`]), whichever folder holds it, so one nearer the centre
/// is larger than any further out; within a ring its songs still tell.
/// Otherwise, in Circles and sized by time listened, it grows and is kept
/// under the ring inside it as a folder is. Before the layout, so the
/// layout makes room.
fn grow_near_centre(mut nodes: Vec<Node>, by_ring: bool) -> Vec<Node> {
    for node in &mut nodes {
        if node.depth == 0 {
            continue;
        }
        node.radius *= ring_growth(node.depth);
        // A folder is one node where its playlists are many: it takes
        // little room to grow, and should stand out from them.
        if node.holds() {
            node.radius *= BRANCH_GROWTH;
        }
    }
    let deepest = nodes.iter().map(|node| node.depth).max().unwrap_or(0);
    if !by_ring {
        let largest = |nodes: &[Node], depth: usize| {
            nodes
                .iter()
                .filter(|node| node.depth == depth)
                .map(|node| node.radius)
                .fold(0.0f32, f32::max)
        };
        for depth in 2..=deepest {
            let cap = largest(&nodes, depth - 1) / LEVEL_STEP;
            if cap <= 0.0 {
                continue;
            }
            for node in nodes.iter_mut().filter(|node| node.depth == depth) {
                node.radius = node.radius.min(cap);
            }
        }
        let first = largest(&nodes, 1);
        for node in nodes.iter_mut().filter(|node| node.depth == 0) {
            node.radius = node.radius.max(first * LEVEL_STEP);
        }
        return nodes;
    }
    // What is beside the open folder sets a ring's sizes; the way back out
    // follows them.
    let largest = |nodes: &[Node], depth: usize, holds: bool| {
        nodes
            .iter()
            .filter(|node| node.depth == depth && node.holds() == holds && !node.away)
            .map(|node| node.radius)
            .fold(0.0f32, f32::max)
    };
    let mut inside = f32::INFINITY;
    let mut first = 0.0f32;
    let mut share = PLAYLIST_SHARE;
    for depth in 1..=deepest {
        let items = largest(&nodes, depth, false);
        let mut ring = largest(&nodes, depth, true).min(inside / LEVEL_STEP);
        if ring <= 0.0 {
            // A ring of playlists alone: as far under the ring inside it as
            // its folders would be, or, next to the root, as they grew.
            ring = if inside.is_finite() {
                (inside * ring_growth(depth) / ring_growth(depth - 1)).min(inside / LEVEL_STEP)
            } else {
                items / share
            };
        }
        if ring > 0.0 {
            let size = if items <= 0.0 {
                1.0
            } else {
                ring * share / items
            };
            for node in nodes.iter_mut().filter(|node| node.depth == depth) {
                if node.holds() {
                    node.radius = node.radius.min(ring);
                } else {
                    node.radius = (node.radius * size).min(ring);
                }
            }
            inside = ring;
            if depth == 1 {
                first = ring;
            }
        }
        share *= SHARE_FALLOFF;
    }
    for node in nodes.iter_mut().filter(|node| node.depth == 0) {
        node.radius = node.radius.max(first * LEVEL_STEP);
    }
    nodes
}

/// How many requests to Spotify a read may take before Sirensong asks
/// first, with Ask before reading a lot from Spotify on.
pub(crate) const HEAVY_READ: u32 = 40;

/// The room the relation graph's choices take under the map on Home.
const RELATION_BAR: f32 = 40.0;

/// The relation graph's nodes: the playlists in focus alone, with no tree
/// between them, the most songs first.
fn relation_nodes(nodes: Vec<Node>) -> Vec<Node> {
    let mut kept: Vec<Node> = nodes
        .into_iter()
        .filter(|node| node.focus && matches!(node.kind, Kind::Item(Page::Playlist(_))))
        .map(|mut node| {
            node.parent = None;
            node.children = Vec::new();
            node.depth = 1;
            node.away = false;
            node
        })
        .collect();
    kept.sort_by(|a, b| b.songs.cmp(&a.songs).then_with(|| a.key.cmp(&b.key)));
    kept
}

/// Where the relation graph places `nodes`, and its related pairs with
/// their strength from 0 to 1. A playlist whose songs are not read yet
/// relates to nothing, so it waits further out until they are.
fn relation_places(
    nodes: &[Node],
    songs: &crate::relations::RelationSongs,
    mode: crate::settings::RelationMode,
) -> (Vec<Place>, Vec<(usize, usize, f32)>) {
    let none = std::collections::HashSet::new();
    let sets: Vec<&std::collections::HashSet<String>> = nodes
        .iter()
        .map(|node| match &node.kind {
            Kind::Item(Page::Playlist(id)) => songs.songs.get(id).map_or(&none, |(_, set)| set),
            _ => &none,
        })
        .collect();
    let keys: Vec<&str> = nodes.iter().map(|node| node.key.as_str()).collect();
    // A unit of a few of the largest playlist's widths, so the weakest
    // relation leaves room between them.
    let largest = nodes.iter().map(|node| node.radius).fold(1.0_f32, f32::max);
    let unit = largest * 6.0;
    let at = crate::relations::layout(&keys, &sets, mode, unit);
    let table = crate::relations::strengths(&sets, mode);
    let strongest = table.iter().flatten().copied().fold(0.0_f32, f32::max);
    let mut edges = Vec::new();
    for (i, row) in table.iter().enumerate() {
        for (j, strength) in row.iter().enumerate().skip(i + 1) {
            if *strength > 0.0 && strongest > 0.0 {
                edges.push((i, j, strength / strongest));
            }
        }
    }
    let places = nodes
        .iter()
        .zip(at)
        .map(|(node, at)| Place {
            at,
            radius: node.radius,
            elbow: 0.0,
        })
        .collect();
    (places, edges)
}

/// Under the relation graph: how it measures relations, and how far it
/// has read the playlists' songs.
fn relation_bar(app: &mut App, ui: &mut egui::Ui, wanted: &[(String, u32)]) {
    use crate::settings::RelationMode;
    let palette = app.palette;
    let locale = app.locale;
    let mode = app.settings.home.map_relation;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
        // Translators: The relation graph's choice of how to measure how related two playlists are.
        theme::text(
            ui,
            gettext(locale, "Closer by:"),
            theme::regular(12.5),
            palette.dim,
        );
        for (choice, label) in [
            // Translators: Relation graph: two playlists are closer the more songs they share.
            (RelationMode::Absolute, gettext(locale, "Songs shared")),
            // Translators: Relation graph: two playlists are closer the larger a share of each the other holds.
            (RelationMode::Relative, gettext(locale, "Share of each")),
        ] {
            let chosen = mode == choice;
            let response = theme::soft_button(ui, &palette, None, &label, chosen);
            response.widget_info(|| {
                egui::WidgetInfo::selected(
                    egui::WidgetType::RadioButton,
                    true,
                    chosen,
                    label.as_ref(),
                )
            });
            if response.clicked() && !chosen {
                app.actions.push(Action::SetMapRelation(choice));
            }
        }
        let read = app.relation_songs.read_count(wanted);
        let failed = wanted
            .iter()
            .filter(|(id, _)| app.relation_songs.failed.contains(id))
            .count();
        if read + failed < wanted.len() && app.relations_read_declined {
            ui.add_space(10.0);
            theme::text(
                ui,
                // Translators: Relation graph: songs were not read, as asked. {read} and {total} are counts of playlists.
                gettext(locale, "Songs read: {read} of {total} playlists")
                    .replace("{read}", &read.to_string())
                    .replace("{total}", &wanted.len().to_string()),
                theme::regular(12.5),
                palette.dim,
            );
            // Translators: Relation graph: a button that asks again before reading the playlists' songs.
            if theme::soft_button(ui, &palette, None, &gettext(locale, "Read songs..."), false)
                .clicked()
            {
                app.actions.push(Action::ReconsiderHeavyRead);
            }
        } else if read + failed < wanted.len() {
            ui.add_space(10.0);
            theme::text(
                ui,
                // Translators: Relation graph: how many playlists' songs have been read so far. {read} and {total} are counts.
                gettext(locale, "Reading songs: {read} of {total} playlists")
                    .replace("{read}", &read.to_string())
                    .replace("{total}", &wanted.len().to_string()),
                theme::regular(12.5),
                palette.dim,
            );
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_millis(250));
        }
    });
}

/// A branch of the round tree from a parent at `from` to a child at `to`,
/// both from the root: out from the parent to the `turn` distance, round
/// that ring to the child's angle, and out to the child. From the root it
/// is a straight line.
fn branch(from: Vec2, to: Vec2, turn: f32, zoom: f32) -> Vec<Vec2> {
    let (inner, outer) = (from.length(), to.length());
    if inner < 1.0 || outer < 1.0 {
        return vec![from, to];
    }
    let (start, end) = (from.y.atan2(from.x), to.y.atan2(to.x));
    let mut sweep = end - start;
    while sweep > PI {
        sweep -= TAU;
    }
    while sweep < -PI {
        sweep += TAU;
    }
    // While things move a parent can be further out than its child.
    let elbow = turn.clamp(inner.min(outer), inner.max(outer));
    let steps = ((sweep.abs() * elbow * zoom / 6.0).ceil() as usize).clamp(1, 48);
    let mut points = Vec::with_capacity(steps + 3);
    points.push(from);
    for step in 0..=steps {
        let angle = start + sweep * step as f32 / steps as f32;
        points.push(vec2(angle.cos(), angle.sin()) * elbow);
    }
    points.push(to);
    points
}

#[cfg(test)]
mod tests;
