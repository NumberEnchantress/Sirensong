//! Widgets shared by every view: covers, cards, track rows, menus, sliders.

use egui::{
    Align, Color32, CornerRadius, Frame, Layout, Margin, Rect, Sense, Stroke, Ui, UiBuilder, Vec2,
    pos2, vec2,
};

use crate::api::models::*;
use crate::app::App;
use crate::i18n::{Locale, gettext, ngettext, pgettext};
use crate::model::{Action, Dialog, DragEntry, DragTrack, Page, RowContext, RowPick};
use crate::theme::{self, Icon, Palette};
use crate::util;

use super::phone::{selecting, touch_screen};

pub const CARD_WIDTH: f32 = 172.0;
/// The cover inside a card, within its 12 point padding.
pub const CARD_ART: f32 = CARD_WIDTH - 24.0;
pub const CARD_GAP: f32 = 14.0;
pub const PAGE_PADDING: f32 = 24.0;

/// Draws an image (or a placeholder) in a square.
pub fn cover(
    ui: &mut Ui,
    palette: &Palette,
    url: Option<&str>,
    size: f32,
    radius: f32,
    fallback: Icon,
) -> Rect {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
    paint_cover(ui, palette, url, rect, radius, fallback, None);
    rect
}

#[derive(Default)]
pub(super) struct CoverSources<'a> {
    pub requested: Option<&'a str>,
    pub previous: Option<&'a str>,
    pub softened: Option<&'a egui::TextureHandle>,
    pub thumbnail: Option<&'a str>,
    pub align_thumbnail: bool,
}

pub fn paint_cover(
    ui: &Ui,
    palette: &Palette,
    url: Option<&str>,
    rect: Rect,
    radius: f32,
    fallback: Icon,
    art: Option<&crate::images::ArtLoader>,
) {
    paint_cover_with_thumbnail(
        ui,
        palette,
        CoverSources {
            requested: url,
            ..Default::default()
        },
        rect,
        radius,
        fallback,
        art,
    );
}

/// Paints the requested cover, keeping a softened thumbnail visible until it
/// is ready.
pub(super) fn paint_cover_with_thumbnail(
    ui: &Ui,
    palette: &Palette,
    sources: CoverSources<'_>,
    rect: Rect,
    radius: f32,
    fallback: Icon,
    art: Option<&crate::images::ArtLoader>,
) {
    if !ui.is_rect_visible(rect) {
        return;
    }
    let corner = CornerRadius::same(radius.min(127.0) as u8);
    let at = |url| CoverAt { url, rect, corner };
    // A copy at this size, or while it is made, the nearest copy of the
    // same artwork already on the GPU.
    let loaded = sources.requested.is_some_and(|url| {
        paint_cover_url(ui, at(url), art, false) || paint_nearest_copy(ui, at(url), art)
    }) || sources
        .previous
        .is_some_and(|url| paint_ready_cover_url(ui, at(url), art))
        || sources.softened.is_some_and(|texture| {
            paint_cover_texture(
                ui,
                egui::load::SizedTexture::from_handle(texture),
                rect,
                corner,
                sources.align_thumbnail,
            );
            true
        })
        || sources
            .thumbnail
            .is_some_and(|url| paint_cover_url(ui, at(url), art, sources.align_thumbnail));
    if !loaded {
        let painter = ui.painter();
        let fill = if palette.dark {
            palette.surface_hover
        } else {
            palette.surface_active
        };
        if radius >= rect.width() / 2.0 - 0.5 {
            painter.circle_filled(rect.center(), rect.width() / 2.0, fill);
        } else {
            painter.rect_filled(rect, corner, fill);
        }
        let icon_size = (rect.width() * 0.42).clamp(12.0, 64.0);
        theme::paint_icon(ui, fallback, rect, icon_size, palette.dim);
    }
}

/// A cover to paint: its artwork, where it goes, and its corners.
#[derive(Clone, Copy)]
struct CoverAt<'a> {
    url: &'a str,
    rect: Rect,
    corner: CornerRadius,
}

/// Paints `cover`'s artwork only if it needs no wait on the network: a
/// copy made from bytes already loaded, or one already on the GPU.
fn paint_ready_cover_url(
    ui: &Ui,
    cover: CoverAt<'_>,
    art: Option<&crate::images::ArtLoader>,
) -> bool {
    art.is_some_and(|art| art.is_ready(cover.url)) && paint_cover_url(ui, cover, art, false)
        || paint_nearest_copy(ui, cover, art)
}

/// The size of the copy of a cover drawn at `rect`.
fn cover_copy_pixels(ui: &Ui, rect: Rect) -> u32 {
    crate::images::cover_pixels(rect.width().max(rect.height()) * ui.ctx().pixels_per_point())
}

/// Paints the copy of `cover`'s artwork already on the GPU that is nearest
/// the size it is drawn at, without asking for one to be made. The artwork
/// loader's bytes may be on their way back from the disk for another size
/// meanwhile; the copy is the texture egui already holds.
fn paint_nearest_copy(ui: &Ui, cover: CoverAt<'_>, art: Option<&crate::images::ArtLoader>) -> bool {
    let Some(art) = art else {
        return false;
    };
    let Some(uri) = art.nearest_copy(cover.url, cover_copy_pixels(ui, cover.rect)) else {
        return false;
    };
    let image = egui::Image::new(uri.as_str())
        .texture_options(crate::images::COVER_TEXTURE)
        .show_loading_spinner(false);
    let Ok(egui::load::TexturePoll::Ready { texture }) =
        image.load_for_size(ui.ctx(), cover.rect.size())
    else {
        return false;
    };
    art.touch(cover.url);
    let [width, height] = [texture.size.x, texture.size.y].map(|side| side.round() as usize);
    art.note_texture(cover.url, &uri, width, height);
    paint_cover_texture(ui, texture, cover.rect, cover.corner, false);
    true
}

/// How long after it was last the playing song's the last song's cover may
/// stand in for the next one's: long enough for a cover to load, short enough
/// that one which cannot be had, or a song after a gap, shows the placeholder.
const PLAYING_COVER_HOLD: f64 = 2.0;

/// The playing song's cover last shown whole in one place, and the input
/// time it was last the one asked for there.
#[derive(Clone)]
struct ShownCover {
    url: std::sync::Arc<str>,
    seen: f64,
}

/// The cover that stands in for `url`'s while it loads: the last one shown,
/// if it was another song's and it was the one asked for a moment ago.
fn stand_in(
    shown: Option<&ShownCover>,
    url: Option<&str>,
    now: f64,
) -> Option<std::sync::Arc<str>> {
    let shown = shown?;
    (url.is_some_and(|url| *shown.url != *url) && now - shown.seen < PLAYING_COVER_HOLD)
        .then(|| std::sync::Arc::clone(&shown.url))
}

/// Paints the playing song's cover. A new song's cover still being made
/// keeps the last song's in its place for a moment, so a change of song
/// does not pass through the placeholder. `key` tells apart the places that
/// show it.
pub fn playing_cover(
    ui: &Ui,
    palette: &Palette,
    art: &crate::images::ArtLoader,
    key: &str,
    url: Option<&str>,
    rect: Rect,
    radius: f32,
) {
    let id = egui::Id::new(("playing-cover", key));
    let now = ui.input(|input| input.time);
    let shown = ui.ctx().data(|data| data.get_temp::<ShownCover>(id));
    let previous = stand_in(shown.as_ref(), url, now);
    paint_cover_with_thumbnail(
        ui,
        palette,
        CoverSources {
            requested: url,
            previous: previous.as_deref(),
            ..Default::default()
        },
        rect,
        radius,
        Icon::Music,
        Some(art),
    );
    // Remembered while its own cover has a copy, from the frame it shows.
    if let Some(url) = url
        && art.has_copy(url)
    {
        let url = match shown {
            Some(shown) if *shown.url == *url => shown.url,
            _ => std::sync::Arc::from(url),
        };
        ui.ctx()
            .data_mut(|data| data.insert_temp(id, ShownCover { url, seen: now }));
    }
}

/// Paints `cover`'s artwork from a copy scaled on the CPU to the pixels it
/// covers, so the GPU holds no more than the screen shows and fine detail
/// survives. Artwork that is not fetched over the network is drawn as it is.
fn paint_cover_url(
    ui: &Ui,
    cover: CoverAt<'_>,
    art: Option<&crate::images::ArtLoader>,
    shift_thumbnail: bool,
) -> bool {
    let CoverAt { url, rect, corner } = cover;
    if let Some(art) = art {
        art.touch(url);
    }
    let scaled = (url.starts_with("https://") || url.starts_with("http://"))
        .then(|| crate::images::scaled_uri(url, cover_copy_pixels(ui, rect)));
    let uri = scaled.as_deref().unwrap_or(url);
    let image = egui::Image::new(uri)
        .texture_options(crate::images::COVER_TEXTURE)
        .show_loading_spinner(false);
    let Ok(egui::load::TexturePoll::Ready { texture }) = image.load_for_size(ui.ctx(), rect.size())
    else {
        return false;
    };
    match art {
        Some(art) => {
            let [width, height] =
                [texture.size.x, texture.size.y].map(|side| side.round() as usize);
            // Only on the frame this copy's texture first appears: the same
            // artwork can be wanted at another size, a row's and a page
            // header's, and releasing the bytes on every frame of the one
            // already made would snatch them from the other each time they
            // came back from the disk, so it never got made.
            if art.note_texture(url, uri, width, height) {
                art.release_bytes(url);
                crate::images::forget_decoded(ui.ctx(), uri);
            }
        }
        // Nothing tracks this cover's copies, so let go of the decoded one
        // as soon as egui holds the texture.
        None => crate::images::forget_decoded(ui.ctx(), uri),
    }
    paint_cover_texture(ui, texture, rect, corner, shift_thumbnail);
    true
}

/// How [`paint_picture`] cuts a picture to its corners.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum PictureShape {
    /// A rectangle with corners of this radius, as egui draws them.
    Rounded(u8),
    /// A circle of this radius, larger than egui's corners reach.
    Circle(f32),
}

/// The shape a picture of `size` with corners of `corner` is drawn as: a
/// circle only when the corners meet, so a rounded square on a zoomed map,
/// whose corners egui can't make as round as asked, keeps its square
/// shape with corners as round as egui makes them, as a cover's does.
pub(crate) fn picture_shape(size: Vec2, corner: f32) -> PictureShape {
    let half = size.x.min(size.y) / 2.0;
    let corner = corner.clamp(0.0, half.max(0.0));
    if corner <= f32::from(u8::MAX) / 2.0 {
        PictureShape::Rounded(corner.round() as u8)
    } else if corner >= half - 0.5 {
        PictureShape::Circle(corner)
    } else {
        PictureShape::Rounded(corner.min(127.0) as u8)
    }
}

/// Paints the picture at `uri`, one whose bytes the app holds (a folder's,
/// round 182), cropped to fill `rect` with corners of `corner`, a circle
/// when that is half its side, and `opacity` of it showing. False until
/// egui holds its texture, so the caller can draw what it would have.
pub(crate) fn paint_picture(
    painter: &egui::Painter,
    uri: &str,
    rect: Rect,
    corner: f32,
    opacity: f32,
) -> bool {
    let image = egui::Image::new(uri)
        .texture_options(crate::images::COVER_TEXTURE)
        .show_loading_spinner(false);
    let Ok(egui::load::TexturePoll::Ready { texture }) =
        image.load_for_size(painter.ctx(), rect.size())
    else {
        return false;
    };
    crate::images::forget_decoded(painter.ctx(), uri);
    let uv = cover_uv(texture.size, rect);
    let tint = Color32::WHITE.gamma_multiply(opacity.clamp(0.0, 1.0));
    let radius = match picture_shape(rect.size(), corner) {
        PictureShape::Rounded(corner) => {
            painter.add(
                egui::epaint::RectShape::filled(rect, CornerRadius::same(corner), tint)
                    .with_texture(texture.id, uv),
            );
            return true;
        }
        PictureShape::Circle(radius) => radius,
    };
    // A circle too large for egui's rectangles' corners: a large map
    // circle, drawn as a fan of triangles about its centre, as fine as it
    // is large.
    let center = rect.center();
    let steps = ((radius * 0.5) as usize).clamp(48, 256);
    let mut mesh = egui::Mesh::with_texture(texture.id);
    let uv_at = |point: egui::Pos2| {
        let at = (point - rect.min) / rect.size();
        pos2(
            egui::lerp(uv.min.x..=uv.max.x, at.x),
            egui::lerp(uv.min.y..=uv.max.y, at.y),
        )
    };
    mesh.colored_vertex(center, tint);
    mesh.vertices[0].uv = uv_at(center);
    for step in 0..=steps {
        let angle = std::f32::consts::TAU * step as f32 / steps as f32;
        let point = center + radius * vec2(angle.cos(), angle.sin());
        mesh.vertices.push(egui::epaint::Vertex {
            pos: point,
            uv: uv_at(point),
            color: tint,
        });
        if step > 0 {
            let at = mesh.vertices.len() as u32;
            mesh.add_triangle(0, at - 2, at - 1);
        }
    }
    painter.add(mesh);
    true
}

/// The part of a texture of `size` that fills `rect` with no bars, its
/// middle, as a cover is cropped.
fn cover_uv(size: Vec2, rect: Rect) -> Rect {
    let image_aspect = size.x / size.y;
    let rect_aspect = rect.width() / rect.height();
    if image_aspect > rect_aspect {
        let visible_width = rect_aspect / image_aspect;
        let inset = (1.0 - visible_width) / 2.0;
        Rect::from_min_max(pos2(inset, 0.0), pos2(1.0 - inset, 1.0))
    } else {
        let visible_height = image_aspect / rect_aspect;
        let inset = (1.0 - visible_height) / 2.0;
        Rect::from_min_max(pos2(0.0, inset), pos2(1.0, 1.0 - inset))
    }
}

fn paint_cover_texture(
    ui: &Ui,
    texture: egui::load::SizedTexture,
    rect: Rect,
    corner: CornerRadius,
    shift_thumbnail: bool,
) {
    let mut uv = cover_uv(texture.size, rect);
    if shift_thumbnail {
        // Spotify's larger rendition lands about one thumbnail texel down
        // and right. Crop the preview's last row and column so it starts in
        // that same position and holds still when the full cover replaces it.
        uv.max -= uv.size() / 64.0;
    }
    egui::Image::new(texture)
        .uv(uv)
        .corner_radius(corner)
        .paint_at(ui, rect);
}

/// A soft drop shadow under a cover or card.
pub fn paint_shadow(ui: &Ui, palette: &Palette, rect: Rect, radius: f32) {
    if !palette.dark {
        return;
    }
    let shadow = egui::epaint::Shadow {
        offset: [0, 10],
        blur: 28,
        spread: 0,
        color: Color32::from_black_alpha(120),
    };
    ui.painter()
        .add(shadow.as_shape(rect, CornerRadius::same(radius as u8)));
}

/// Fills `rect` with a vertical gradient from `top` to `bottom`.
pub fn paint_vertical_gradient(ui: &Ui, rect: Rect, top: Color32, bottom: Color32) {
    ui.painter().add(vertical_gradient(rect, top, bottom));
}

/// A gradient shape whose bounds can be set after laying out its content.
pub fn vertical_gradient(rect: Rect, top: Color32, bottom: Color32) -> egui::Shape {
    let mut mesh = egui::Mesh::default();
    mesh.colored_vertex(rect.left_top(), top);
    mesh.colored_vertex(rect.right_top(), top);
    mesh.colored_vertex(rect.right_bottom(), bottom);
    mesh.colored_vertex(rect.left_bottom(), bottom);
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(0, 2, 3);
    egui::Shape::mesh(mesh)
}

/// Lays out only the rows that intersect the visible area of the enclosing
/// scroll view. Every row must occupy exactly `row_height`.
pub fn virtual_rows(
    ui: &mut Ui,
    count: usize,
    row_height: f32,
    mut row: impl FnMut(&mut Ui, usize),
) {
    if count == 0 {
        return;
    }
    let previous_spacing = ui.spacing().item_spacing;
    ui.spacing_mut().item_spacing.y = 0.0;
    let clip = ui.clip_rect();
    let start_y = ui.cursor().top();
    let width = ui.available_width();
    // Retain a neighbour on either side so Tab can focus it and scroll it in.
    let first = (((clip.top() - start_y) / row_height).floor().max(0.0) as usize)
        .min(count)
        .saturating_sub(1);
    let last = (((clip.bottom() - start_y) / row_height).ceil().max(0.0) as usize + 1).min(count);
    if first > 0 {
        ui.allocate_space(vec2(width, first as f32 * row_height));
    }
    for index in first..last {
        row(ui, index);
    }
    if last < count {
        ui.allocate_space(vec2(width, (count - last) as f32 * row_height));
    }
    ui.spacing_mut().item_spacing = previous_spacing;
}

/// A wrapping grid of cards, laid out row by row so only visible cards are
/// measured and painted.
pub fn virtual_wrapped_cards(
    ui: &mut Ui,
    count: usize,
    card_height: f32,
    mut card: impl FnMut(&mut Ui, usize),
) {
    if count == 0 {
        return;
    }
    let spacing = CARD_GAP / 2.0;
    let row_width = ui.available_width().max(CARD_WIDTH);
    let cards_per_row = ((row_width + spacing) / (CARD_WIDTH + spacing))
        .floor()
        .max(1.0) as usize;
    let row_count = count.div_ceil(cards_per_row);
    // CARD_GAP is already in the row height. Do not also inherit item_spacing.y.
    let previous_spacing = ui.spacing().item_spacing;
    ui.spacing_mut().item_spacing.y = 0.0;
    let grid_id = ui.unique_id().with("virtual-card");
    virtual_rows(ui, row_count, card_height + CARD_GAP, |ui, row| {
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(spacing, CARD_GAP);
            let start = row * cards_per_row;
            let end = (start + cards_per_row).min(count);
            for index in start..end {
                ui.scope_builder(UiBuilder::new().id(grid_id.with(index)), |ui| {
                    card(ui, index);
                });
            }
        });
        ui.allocate_space(vec2(row_width, CARD_GAP));
    });
    ui.spacing_mut().item_spacing = previous_spacing;
}

/// Asks for the next page when the user scrolls near the end of a list.
pub fn load_more_when_near_end(ui: &Ui, app: &mut App, page: Page, can_load: bool) {
    if !can_load {
        return;
    }
    let clip = ui.clip_rect();
    let cursor = ui.cursor().top();
    if cursor - clip.bottom() < 900.0 {
        app.actions.push(Action::LoadMore(page));
    }
}

/// One entry in a popup menu. Closes the menu when chosen.
pub fn menu_item(ui: &mut Ui, palette: &Palette, icon: Option<Icon>, label: &str) -> bool {
    menu_item_enabled(ui, palette, icon, label, true)
}

pub fn menu_item_enabled(
    ui: &mut Ui,
    palette: &Palette,
    icon: Option<Icon>,
    label: &str,
    enabled: bool,
) -> bool {
    menu_item_response(ui, palette, icon, label, enabled, false).1
}

/// A menu item that may be highlighted as the keyboard's choice, as the
/// pointer would highlight it. Returns its response and whether it was
/// clicked.
fn menu_item_response(
    ui: &mut Ui,
    palette: &Palette,
    icon: Option<Icon>,
    label: &str,
    enabled: bool,
    highlighted: bool,
) -> (egui::Response, bool) {
    let width = ui.available_width();
    let (rect, response) = ui.allocate_exact_size(
        vec2(width, 28.0),
        if enabled {
            Sense::click()
        } else {
            Sense::hover()
        },
    );
    if ui.is_rect_visible(rect) {
        if (response.hovered() || highlighted) && enabled {
            ui.painter()
                .rect_filled(rect, CornerRadius::same(6), palette.surface_hover);
        }
        let color = if enabled { palette.text } else { palette.dim };
        let mut x = rect.left() + 10.0;
        if let Some(icon) = icon {
            let icon_rect =
                Rect::from_center_size(pos2(x + 8.0, rect.center().y), Vec2::splat(16.0));
            icon.image(
                if enabled {
                    palette.secondary
                } else {
                    palette.dim
                },
                16.0,
            )
            .paint_at(ui, icon_rect);
            x += 26.0;
        }
        // A playlist can be named a paragraph; the label ends at the menu's
        // edge instead of running past it.
        let galley = crate::bidi::layout(
            ui.painter(),
            label,
            theme::regular(13.5),
            color,
            (rect.right() - 10.0 - x).max(0.0),
            1,
            Some(crate::bidi::ELLIPSIS),
        );
        let text_rect = Rect::from_min_max(
            pos2(x, rect.center().y - galley.size().y / 2.0),
            pos2(rect.right() - 10.0, rect.center().y + galley.size().y / 2.0),
        );
        ui.painter()
            .galley(crate::bidi::galley_pos(text_rect, &galley), galley, color);
    }
    response.widget_info(|| {
        let mut info =
            egui::WidgetInfo::labeled(egui::WidgetType::Button, enabled && ui.is_enabled(), label);
        if highlighted {
            info.selected = Some(true);
        }
        info
    });
    theme::focus_ring(ui, &response);
    if enabled {
        crate::autoscroll::row(ui, &response);
    }
    let clicked = enabled && response.clicked();
    if clicked {
        ui.close();
    }
    (response, clicked)
}

/// One entry in a popup menu that opens a child submenu.
pub fn menu_submenu<R>(
    ui: &mut Ui,
    palette: &Palette,
    icon: Option<Icon>,
    label: &str,
    add_contents: impl FnOnce(&mut Ui) -> R,
) -> Option<egui::InnerResponse<R>> {
    submenu(ui, palette, icon, label, None, add_contents)
}

/// A submenu that holds a field to type in. A click inside it focuses the
/// field or scrolls its list instead of closing the menu; its entries still
/// close the menu when chosen.
pub(crate) fn menu_submenu_with_field<R>(
    ui: &mut Ui,
    palette: &Palette,
    icon: Option<Icon>,
    label: &str,
    add_contents: impl FnOnce(&mut Ui) -> R,
) -> Option<egui::InnerResponse<R>> {
    submenu(
        ui,
        palette,
        icon,
        label,
        Some(egui::PopupCloseBehavior::CloseOnClickOutside),
        add_contents,
    )
}

fn submenu<R>(
    ui: &mut Ui,
    palette: &Palette,
    icon: Option<Icon>,
    label: &str,
    close_behavior: Option<egui::PopupCloseBehavior>,
    add_contents: impl FnOnce(&mut Ui) -> R,
) -> Option<egui::InnerResponse<R>> {
    let width = ui.available_width();
    let (rect, response) = ui.allocate_exact_size(vec2(width, 28.0), Sense::click());
    let is_in_menu = egui::menu::is_in_menu(ui);
    let submenu_id = egui::menu::SubMenu::id_from_widget_id(response.id);
    let is_open = if is_in_menu {
        egui::menu::MenuState::from_ui(ui, |state, _| state.open_item == Some(submenu_id))
    } else {
        egui::Popup::menu(&response).is_open()
    };

    if ui.is_rect_visible(rect) {
        if response.hovered() || is_open {
            ui.painter()
                .rect_filled(rect, CornerRadius::same(6), palette.surface_hover);
        }
        let color = palette.text;
        let mut x = rect.left() + 10.0;
        if let Some(icon) = icon {
            let icon_rect =
                Rect::from_center_size(pos2(x + 8.0, rect.center().y), Vec2::splat(16.0));
            icon.image(palette.secondary, 16.0).paint_at(ui, icon_rect);
            x += 26.0;
        }

        let arrow_galley = crate::bidi::layout(
            ui.painter(),
            egui::menu::SubMenuButton::RIGHT_ARROW,
            theme::regular(11.0),
            palette.secondary,
            16.0,
            1,
            None,
        );
        let arrow_width = arrow_galley.size().x;
        let arrow_rect = Rect::from_min_max(
            pos2(
                rect.right() - 10.0 - arrow_width,
                rect.center().y - arrow_galley.size().y / 2.0,
            ),
            pos2(
                rect.right() - 10.0,
                rect.center().y + arrow_galley.size().y / 2.0,
            ),
        );
        ui.painter().galley(
            crate::bidi::galley_pos(arrow_rect, &arrow_galley),
            arrow_galley,
            palette.secondary,
        );

        let max_text_width = (rect.right() - 10.0 - arrow_width - 6.0 - x).max(0.0);
        let galley = crate::bidi::layout(
            ui.painter(),
            label,
            theme::regular(13.5),
            color,
            max_text_width,
            1,
            Some(crate::bidi::ELLIPSIS),
        );
        let text_rect = Rect::from_min_max(
            pos2(x, rect.center().y - galley.size().y / 2.0),
            pos2(
                rect.right() - 10.0 - arrow_width - 6.0,
                rect.center().y + galley.size().y / 2.0,
            ),
        );
        ui.painter()
            .galley(crate::bidi::galley_pos(text_rect, &galley), galley, color);
    }
    response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::WidgetType::Button, ui.is_enabled(), label)
    });
    theme::focus_ring(ui, &response);
    let mut config = egui::menu::MenuConfig::find(ui);
    if let Some(close_behavior) = close_behavior {
        config = config.close_behavior(close_behavior);
    }
    if is_in_menu {
        egui::menu::SubMenu::new()
            .config(config)
            .show(ui, &response, add_contents)
    } else {
        egui::Popup::menu(&response)
            .close_behavior(config.close_behavior)
            .style(config.style.clone())
            .info(
                egui::UiStackInfo::new(egui::UiKind::Menu)
                    .with_tag_value(egui::menu::MenuConfig::MENU_CONFIG_TAG, config),
            )
            .show(add_contents)
    }
}

pub fn menu_separator(ui: &mut Ui, palette: &Palette) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 9.0), Sense::hover());
    ui.painter().hline(
        rect.x_range().shrink(6.0),
        rect.center().y,
        Stroke::new(1.0, palette.outline),
    );
}

/// The frame every popup menu uses.
/// How far a menu placed by hand stands off the button it opens from.
pub const MENU_GAP: f32 = 12.0;

/// Where a menu placed by hand opens from `button` in `screen`: below it
/// when the button is in the top half, above it in the bottom half, and
/// lined up with its left or right edge, whichever is nearer the window's
/// side, so it opens away from the nearest edges. The point and the
/// corner of the menu that sits there.
pub fn beside(button: egui::Rect, screen: egui::Rect) -> (egui::Pos2, egui::Align2) {
    let below = button.center().y < screen.center().y;
    let right = button.center().x > screen.center().x;
    let y = if below {
        button.bottom() + MENU_GAP
    } else {
        button.top() - MENU_GAP
    };
    let x = if right { button.right() } else { button.left() };
    let corner = match (right, below) {
        (false, true) => egui::Align2::LEFT_TOP,
        (true, true) => egui::Align2::RIGHT_TOP,
        (false, false) => egui::Align2::LEFT_BOTTOM,
        (true, false) => egui::Align2::RIGHT_BOTTOM,
    };
    (egui::pos2(x, y), corner)
}

/// How an [`egui::Popup`] menu stands to `button` in `screen`, as
/// [`beside`] places one by hand: below it in the top half, above it in
/// the bottom half, lined up with the edge nearer the window's side.
pub fn beside_align(button: egui::Rect, screen: egui::Rect) -> egui::RectAlign {
    let below = button.center().y < screen.center().y;
    let right = button.center().x > screen.center().x;
    match (right, below) {
        (false, true) => egui::RectAlign::BOTTOM_START,
        (true, true) => egui::RectAlign::BOTTOM_END,
        (false, false) => egui::RectAlign::TOP_START,
        (true, false) => egui::RectAlign::TOP_END,
    }
}

pub fn menu_frame(palette: &Palette) -> egui::Frame {
    egui::Frame::new()
        .fill(palette.overlay)
        .stroke(Stroke::new(1.0, palette.outline))
        .corner_radius(CornerRadius::same(theme::RADIUS))
        .inner_margin(egui::Margin::same(6))
        .shadow(egui::epaint::Shadow {
            offset: [0, 6],
            blur: 20,
            spread: 0,
            color: palette.shadow,
        })
}

/// Context menu for actions on selected tracks.
///
/// Tracks stay in table order rather than selection order.
pub fn picked_menu(
    ui: &mut Ui,
    app: &mut App,
    songs: &[PlayableItem],
    positions: &[u32],
    editable_playlist: Option<&(String, Option<String>)>,
) {
    let palette = app.palette;
    let locale = app.locale;
    ui.set_min_width(220.0);
    ui.set_max_width(300.0);
    let count = songs.len();
    let uris: Vec<String> = songs.iter().map(|item| item.uri().to_string()).collect();
    ui.add_space(4.0);
    ui.horizontal(|ui| {
        ui.add_space(10.0);
        ui.label(
            egui::RichText::new(
                ngettext(
                    locale,
                    // Translators: Keep {count} exactly as written. It becomes the number of selected songs.
                    "{count} song",
                    "{count} songs",
                    count as u32,
                )
                .replace("{count}", &count.to_string()),
            )
            .font(theme::medium(12.0))
            .color(palette.secondary),
        );
    });
    ui.add_space(4.0);
    menu_separator(ui, &palette);
    // Local files queue only on this computer's player (#1002); the
    // others in the selection still go.
    let queueable = songs.iter().any(|item| app.can_queue(item.uri()));
    if menu_item_enabled(
        ui,
        &palette,
        Some(Icon::SkipForward),
        &gettext(locale, "Play next"),
        app.queue_locally_reorderable() && queueable,
    ) {
        app.actions.push(Action::PlayNext {
            items: songs.to_vec(),
        });
    }
    if menu_item_enabled(
        ui,
        &palette,
        Some(Icon::ListEnd),
        &gettext(locale, "Add to queue"),
        queueable,
    ) {
        app.actions.push(Action::QueueMany {
            songs: songs
                .iter()
                .map(|item| (item.uri().to_string(), item.name().to_string()))
                .collect(),
        });
    }
    // Set one explicit saved state for the full selection.
    let all_saved = uris.iter().all(|uri| app.is_saved(uri).unwrap_or(false));
    let (icon, text) = if all_saved {
        (
            Icon::HeartFilled,
            gettext(locale, "Remove from Liked Songs"),
        )
    } else {
        (Icon::Heart, gettext(locale, "Save to Liked Songs"))
    };
    if menu_item(ui, &palette, Some(icon), &text) {
        app.actions.push(Action::SetSavedMany {
            uris: uris.clone(),
            saved: !all_saved,
        });
    }
    // One entry covers the whole selection on both the unsorted context and
    // a sorted or filtered view. The caller only passes a playlist when
    // every picked row shares it.
    if let Some((playlist_id, _)) = editable_playlist
        && menu_item(
            ui,
            &palette,
            Some(Icon::Minus),
            &gettext(locale, "Remove from this playlist"),
        )
    {
        app.actions.push(Action::RemoveFromPlaylist {
            playlist_id: playlist_id.clone(),
            uris: uris.clone(),
            positions: positions.to_vec(),
        });
    }
    add_to_playlist_menu(ui, app, songs);
}

fn add_to_playlist_menu(ui: &mut Ui, app: &mut App, items: &[PlayableItem]) {
    add_to_playlist_menu_for(ui, app, Adding::Items(items));
}

/// The **Add to playlist** submenu for what `adding` names.
fn add_to_playlist_menu_for(ui: &mut Ui, app: &mut App, adding: Adding<'_>) {
    let query_id = ui.make_persistent_id("add-to-playlist-query");
    let palette = app.palette;
    let opened = menu_submenu_with_field(
        ui,
        &palette,
        Some(Icon::ListPlus),
        &gettext(app.locale, "Add to playlist"),
        |ui| {
            let frame = ui.ctx().cumulative_frame_nr();
            let previous = ui
                .data(|data| data.get_temp::<(u64, String)>(query_id))
                .filter(|(last_frame, _)| frame.saturating_sub(*last_frame) <= 1);
            let fresh = previous.is_none();
            let mut query = previous.map(|(_, query)| query).unwrap_or_default();
            let field = playlist_picker_for(ui, app, adding, &mut query, None);
            if fresh {
                field.request_focus();
            }
            ui.data_mut(|data| data.insert_temp(query_id, (frame, query)));
            picker_views(ui, app, || match adding {
                Adding::Items(items) => crate::model::PickTarget::AddItems(items.to_vec()),
                Adding::Playlist(from) => crate::model::PickTarget::AddPlaylist(from.to_string()),
                Adding::Album { id, name } => crate::model::PickTarget::AddAlbum {
                    id: id.to_string(),
                    name: name.to_string(),
                },
            });
        },
    );
    if opened.is_none() {
        ui.data_mut(|data| data.remove::<(u64, String)>(query_id));
    }
}

/// The foot of a picker menu: its choices in a window of their own, as a
/// list or on the map in any of its layouts, one click each. `target`
/// names what they are chosen for.
pub(crate) fn picker_views(
    ui: &mut Ui,
    app: &mut App,
    target: impl FnOnce() -> crate::model::PickTarget,
) {
    use crate::model::PickView;
    use crate::settings::MapLayout;
    let palette = app.palette;
    let locale = app.locale;
    let target = target();
    // Relations places playlists alone, so it has no folder to move into.
    let folders = matches!(target, crate::model::PickTarget::Folder(_));
    menu_separator(ui, &palette);
    let mut opened = None;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 2.0;
        // Translators: A picker menu's foot: show its choices in a window, as a list or on the map.
        theme::text(
            ui,
            gettext(locale, "Show in a window:"),
            theme::regular(12.0),
            palette.dim,
        );
        for (view, icon, label) in [
            // Translators: A picker window's view: the choices as a list.
            (PickView::List, Icon::LayoutList, gettext(locale, "List")),
            (
                PickView::Map(MapLayout::Tree),
                Icon::MapTree,
                gettext(locale, "Tree"),
            ),
            (
                PickView::Map(MapLayout::Circles),
                Icon::MapCircles,
                gettext(locale, "Circles"),
            ),
            (
                PickView::Map(MapLayout::Graph),
                Icon::Network,
                gettext(locale, "Relations"),
            ),
        ] {
            if folders && view == PickView::Map(MapLayout::Graph) {
                continue;
            }
            if theme::icon_button(ui, icon, 16.0, palette.secondary, palette.text, &label).clicked()
            {
                opened = Some(view);
            }
        }
    });
    if let Some(view) = opened {
        app.actions.push(Action::OpenPicker(target, view));
        ui.close();
    }
}

/// What a playlist picker adds: songs in hand, every song of the playlist
/// with this id, or every song of the album with this id and name.
#[derive(Clone, Copy)]
pub(crate) enum Adding<'a> {
    Items(&'a [PlayableItem]),
    Playlist(&'a str),
    Album { id: &'a str, name: &'a str },
}

impl Adding<'_> {
    /// The action that adds them to the playlist chosen.
    pub(crate) fn action(self, playlist_id: &str, playlist_name: &str) -> Action {
        match self {
            Self::Items(items) => Action::AddToPlaylist {
                playlist_id: playlist_id.to_string(),
                playlist_name: playlist_name.to_string(),
                items: items.to_vec(),
            },
            Self::Playlist(from) => Action::AddPlaylistToPlaylist {
                from: from.to_string(),
                playlist_id: playlist_id.to_string(),
                playlist_name: playlist_name.to_string(),
            },
            Self::Album { id, name } => Action::AddAlbumToPlaylist {
                album: id.to_string(),
                album_name: name.to_string(),
                playlist_id: playlist_id.to_string(),
                playlist_name: playlist_name.to_string(),
            },
        }
    }
}

/// The heart's choices while its menu is open: whether the playing song
/// stays in Liked Songs and which playlists should hold it. Nothing changes
/// until Done.
#[derive(Clone)]
pub(crate) struct PlaylistChecks {
    /// The song the menu opened for.
    pub uri: String,
    pub liked: bool,
    /// Whether the song was liked when the menu opened: Done changes Liked
    /// Songs only where the check was changed since.
    liked_at_open: bool,
    /// The playlists known to hold the song when the menu opened.
    holding: std::collections::BTreeSet<String>,
    /// The playlists not read far enough to tell. Done never takes the song
    /// out of one, and adding to one first looks for it there.
    unread: std::collections::BTreeSet<String>,
    chosen: std::collections::BTreeSet<String>,
}

/// The mark at the end of a checklist row.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum Mark {
    Checked,
    Unchecked,
    /// Unchecked, though the playlist may already hold the song.
    Unknown,
}

impl PlaylistChecks {
    /// The song, checked in Liked Songs as `liked` says, with a check on
    /// each playlist known to hold it.
    pub(crate) fn new(app: &App, item: &PlayableItem, liked: bool) -> Self {
        let mut holding = std::collections::BTreeSet::new();
        let mut unread = std::collections::BTreeSet::new();
        for (id, _) in app.editable_playlists() {
            match app.playlist_holds(&id, item.uri()) {
                Some(false) => {}
                Some(true) => {
                    holding.insert(id);
                }
                None => {
                    unread.insert(id);
                }
            }
        }
        Self {
            uri: item.uri().to_string(),
            liked,
            liked_at_open: liked,
            chosen: holding.clone(),
            holding,
            unread,
        }
    }

    pub(crate) fn mark(&self, id: &str) -> Mark {
        if self.chosen.contains(id) {
            Mark::Checked
        } else if self.unread.contains(id) {
            Mark::Unknown
        } else {
            Mark::Unchecked
        }
    }

    /// Settles the playlists that were unread when the menu opened and are
    /// known now, as their copies on disk come in: one found to hold the
    /// song is checked, as it would have been had it been known at once.
    fn refresh(&mut self, app: &App) {
        let settled: Vec<(String, bool)> = self
            .unread
            .iter()
            .filter_map(|id| Some((id.clone(), app.playlist_holds(id, &self.uri)?)))
            .collect();
        for (id, holds) in settled {
            self.unread.remove(&id);
            if holds {
                self.holding.insert(id.clone());
                self.chosen.insert(id);
            }
        }
    }

    fn toggle(&mut self, id: &str) {
        if !self.chosen.remove(id) {
            self.chosen.insert(id.to_string());
        }
    }

    /// What Done asks of Liked Songs for `uri`, now `saved_now`: nothing
    /// unless the Liked Songs check was changed since the menu opened, and
    /// nothing if the song already stands as the check says, so a like that
    /// comes or becomes known while the menu is open is never undone.
    pub(crate) fn saved_change(&self, uri: &str, saved_now: bool) -> Option<Action> {
        (self.liked != self.liked_at_open && self.liked != saved_now)
            .then(|| Action::ToggleSaved(uri.to_string()))
    }

    /// What Done asks of the playlists, as one action: `item` added to each
    /// newly checked one and taken out of each unchecked one that held it.
    /// None when no playlist changes.
    pub(crate) fn changes(&self, app: &App, item: &PlayableItem) -> Option<Action> {
        let mut add = Vec::new();
        let mut remove = Vec::new();
        for (id, name) in app.editable_playlists() {
            match (self.holding.contains(&id), self.chosen.contains(&id)) {
                (false, true) => add.push((id, name)),
                (true, false) => remove.push(id),
                _ => {}
            }
        }
        if add.is_empty() && remove.is_empty() {
            return None;
        }
        Some(Action::UpdatePlaylists {
            item: Box::new(item.clone()),
            add,
            remove,
        })
    }
}

/// Shared by single-item and selection menus. Filtering is local and keeps
/// the existing playlist edit permissions and library order. With `checks`,
/// as the heart's menu, Liked Songs leads the list and a click or Enter
/// checks a playlist instead of adding to it.
pub(crate) fn playlist_picker(
    ui: &mut Ui,
    app: &mut App,
    items: &[PlayableItem],
    query: &mut String,
    checks: Option<&mut PlaylistChecks>,
) -> egui::Response {
    playlist_picker_for(ui, app, Adding::Items(items), query, checks)
}

/// [`playlist_picker`] for what `adding` names. A playlist is not offered
/// to itself, and a new one is made only for songs in hand.
pub(crate) fn playlist_picker_for(
    ui: &mut Ui,
    app: &mut App,
    adding: Adding<'_>,
    query: &mut String,
    mut checks: Option<&mut PlaylistChecks>,
) -> egui::Response {
    let palette = app.palette;
    let locale = app.locale;
    ui.set_min_width(220.0);
    ui.set_max_width(300.0);
    let width = ui.available_width();
    let field_id = ui.make_persistent_id("playlist-filter");
    let highlight_id = ui.make_persistent_id("playlist-highlight");
    let mut playlists = app.editable_playlists();
    if let Adding::Playlist(from) = adding {
        playlists.retain(|(id, _)| id != from);
    }
    // On opening, the copies on disk of the playlists not yet read are
    // read, so the playlists that already hold the songs can lead the list.
    let opened_id = ui.make_persistent_id("playlist-holds-asked");
    let frame = ui.ctx().cumulative_frame_nr();
    let opened = ui
        .data(|data| data.get_temp::<u64>(opened_id))
        .is_none_or(|last| frame.saturating_sub(last) > 1);
    ui.data_mut(|data| data.insert_temp(opened_id, frame));
    if opened && matches!(adding, Adding::Items(items) if !items.is_empty()) {
        app.want_playlist_holds();
    }
    if let Some(checks) = checks.as_deref_mut() {
        checks.refresh(app);
    }
    // The playlists that already hold the songs, first, in library order,
    // as Spotify lists them: the heart's menu keeps those known when it
    // opened, so a row never moves under the pointer as it is checked.
    let held: std::collections::HashSet<String> = match (adding, checks.as_deref()) {
        (_, Some(checks)) => checks.holding.iter().cloned().collect(),
        (Adding::Items(items), None) => {
            let uris: Vec<&str> = items.iter().map(PlayableItem::uri).collect();
            app.playlists_holding(&uris)
        }
        _ => std::collections::HashSet::new(),
    };
    playlists.sort_by_key(|(id, _)| !held.contains(id));
    let matching = |query: &str| {
        let needle = query.trim().to_lowercase();
        playlists
            .iter()
            .filter(move |(_, name)| name.to_lowercase().contains(&needle))
            .count()
    };
    // The keyboard's choice among the matches, for the filter it was made
    // under. Typing chooses the first match; Up and Down move the choice
    // and Enter adds to it. The keys are taken before the field sees them.
    // Like the filter itself, the choice lasts while the menu is drawn.
    let (mut highlighted, chosen_for) = ui
        .data(|data| data.get_temp::<(u64, Option<usize>, String)>(highlight_id))
        .filter(|(last_frame, _, _)| frame.saturating_sub(*last_frame) <= 1)
        .map(|(_, highlighted, query)| (highlighted, query))
        .unwrap_or_default();
    let mut moved = false;
    let mut enter = false;
    if ui.memory(|memory| memory.has_focus(field_id)) {
        let count = matching(query);
        let (down, up, pressed) = ui.input_mut(|input| {
            (
                input.count_and_consume_key(egui::Modifiers::NONE, egui::Key::ArrowDown),
                input.count_and_consume_key(egui::Modifiers::NONE, egui::Key::ArrowUp),
                highlighted.is_some_and(|index| index < count)
                    && input.consume_key(egui::Modifiers::NONE, egui::Key::Enter),
            )
        });
        enter = pressed;
        if count > 0 && down + up > 0 {
            moved = true;
            let last = count - 1;
            let mut index = highlighted.map(|index| index.min(last));
            for _ in 0..down {
                index = Some(index.map_or(0, |index| (index + 1).min(last)));
            }
            for _ in 0..up {
                index = Some(index.map_or(last, |index| index.saturating_sub(1)));
            }
            highlighted = index;
        }
    }
    let field = search_field(
        ui,
        &palette,
        locale,
        field_id,
        query,
        &gettext(locale, "Filter playlists"),
        width,
    );
    if *query != chosen_for {
        highlighted = (!query.trim().is_empty()).then_some(0);
    }
    ui.add_space(4.0);
    if let Adding::Items(items) = adding {
        if menu_item(
            ui,
            &palette,
            Some(Icon::Plus),
            &gettext(locale, "New playlist"),
        ) {
            app.actions.push(Action::ShowDialog(Dialog::CreatePlaylist {
                name: String::new(),
                public: false,
                add_uris: items.iter().map(|item| item.uri().to_string()).collect(),
                into: None,
            }));
        }
        menu_separator(ui, &palette);
    }
    let needle = query.trim().to_lowercase();
    let matches: Vec<_> = playlists
        .iter()
        .filter(|(_, name)| name.to_lowercase().contains(&needle))
        .collect();
    highlighted = highlighted.filter(|index| *index < matches.len());
    ui.data_mut(|data| data.insert_temp(highlight_id, (frame, highlighted, query.clone())));
    if enter && let Some((id, name)) = highlighted.and_then(|index| matches.get(index)) {
        if let Some(checks) = checks.as_deref_mut() {
            checks.toggle(id);
        } else {
            app.actions.push(adding.action(id, name));
            ui.close();
        }
    }
    if let Some(checks) = checks.as_deref_mut() {
        let (_, clicked) = picker_row(
            ui,
            &palette,
            |ui, rect| super::sidebar::liked_cover(ui, rect, 4.0),
            &gettext(locale, "Liked Songs"),
            false,
            Some(if checks.liked {
                Mark::Checked
            } else {
                Mark::Unchecked
            }),
        );
        if clicked {
            checks.liked = !checks.liked;
        }
    }
    if matches.is_empty() {
        theme::subtle(
            ui,
            &palette,
            &if needle.is_empty() {
                gettext(locale, "No editable playlists")
            } else {
                gettext(locale, "No matching playlists")
            },
        );
    }
    // The popup lays out within last frame's size, so a list a filter has
    // shrunk would stay that short once the filter is cleared. Asking for
    // the full height lets it grow back; it still shrinks to fit its rows.
    let list_height = 320.0;
    let art = app.backend.art().clone();
    // Every row's cover, read in one pass over the library: the stand-in
    // picture while Vacuum is on, as in the sidebar.
    let covers: std::collections::HashMap<String, String> = app
        .library
        .playlists
        .get()
        .into_iter()
        .flatten()
        .filter_map(|playlist| Some((playlist.id.clone(), playlist.shown_image(64)?)))
        .collect();
    crate::autoscroll::show(
        ui,
        egui::ScrollArea::vertical()
            .id_salt("filtered-playlists")
            .max_height(list_height)
            .min_scrolled_height(list_height),
        egui::Vec2b::new(false, true),
        |ui| {
            let leading = matches
                .iter()
                .take_while(|(id, _)| held.contains(id))
                .count();
            if leading > 0 {
                // Translators: Add to playlist menu: heads the playlists that already hold the song, listed first.
                theme::subtle(ui, &palette, &gettext(locale, "Already in"));
            }
            let all = matches.len();
            for (index, (id, name)) in matches.into_iter().enumerate() {
                if index == leading && leading > 0 && leading < all {
                    menu_separator(ui, &palette);
                }
                ui.push_id(id, |ui| {
                    let chosen = highlighted == Some(index);
                    let image = covers.get(id).map(String::as_str);
                    let (row, clicked) = picker_row(
                        ui,
                        &palette,
                        |ui, rect| {
                            paint_cover(ui, &palette, image, rect, 4.0, Icon::Music, Some(&art))
                        },
                        name,
                        chosen,
                        checks.as_deref().map(|checks| checks.mark(id)),
                    );
                    if chosen && moved {
                        row.scroll_to_me(None);
                    }
                    if clicked {
                        if let Some(checks) = checks.as_deref_mut() {
                            checks.toggle(id);
                        } else {
                            app.actions.push(adding.action(id, name));
                        }
                    }
                });
            }
        },
    );
    field
}

/// A playlist in the picker, with its cover. A row with a `mark` shows a
/// check that a click turns on or off, leaving the menu open; otherwise a
/// click closes the menu.
fn picker_row(
    ui: &mut Ui,
    palette: &Palette,
    cover: impl FnOnce(&Ui, Rect),
    label: &str,
    highlighted: bool,
    mark: Option<Mark>,
) -> (egui::Response, bool) {
    let width = ui.available_width();
    let (rect, response) = ui.allocate_exact_size(vec2(width, 36.0), Sense::click());
    if ui.is_rect_visible(rect) {
        if response.hovered() || highlighted {
            ui.painter()
                .rect_filled(rect, CornerRadius::same(6), palette.surface_hover);
        }
        let cover_rect =
            Rect::from_center_size(pos2(rect.left() + 20.0, rect.center().y), Vec2::splat(28.0));
        cover(ui, cover_rect);
        let x = cover_rect.right() + 10.0;
        let right = rect.right() - if mark.is_some() { 36.0 } else { 10.0 };
        let galley = crate::bidi::layout(
            ui.painter(),
            label,
            theme::regular(13.5),
            palette.text,
            (right - x).max(0.0),
            1,
            Some(crate::bidi::ELLIPSIS),
        );
        let text_rect = Rect::from_min_max(
            pos2(x, rect.center().y - galley.size().y / 2.0),
            pos2(right, rect.center().y + galley.size().y / 2.0),
        );
        ui.painter().galley(
            crate::bidi::galley_pos(text_rect, &galley),
            galley,
            palette.text,
        );
        if let Some(mark) = mark {
            let center = pos2(rect.right() - 20.0, rect.center().y);
            match mark {
                Mark::Checked => {
                    ui.painter().circle_filled(center, 9.0, palette.accent);
                    Icon::Check
                        .image(palette.on_accent, 12.0)
                        .paint_at(ui, Rect::from_center_size(center, Vec2::splat(12.0)));
                }
                Mark::Unchecked => {
                    ui.painter()
                        .circle_stroke(center, 8.5, Stroke::new(1.5, palette.secondary));
                }
                Mark::Unknown => {
                    let faint = palette.secondary.gamma_multiply(0.4);
                    ui.painter()
                        .circle_stroke(center, 8.5, Stroke::new(1.5, faint));
                }
            }
        }
    }
    response.widget_info(|| match mark {
        Some(mark) => {
            let checked = mark == Mark::Checked;
            egui::WidgetInfo::selected(egui::WidgetType::Checkbox, ui.is_enabled(), checked, label)
        }
        None => {
            let mut info =
                egui::WidgetInfo::labeled(egui::WidgetType::Button, ui.is_enabled(), label);
            if highlighted {
                info.selected = Some(true);
            }
            info
        }
    });
    theme::focus_ring(ui, &response);
    crate::autoscroll::row(ui, &response);
    let clicked = response.clicked();
    if clicked && mark.is_none() {
        ui.close();
    }
    (response, clicked)
}

pub fn item_menu(
    ui: &mut Ui,
    app: &mut App,
    item: &PlayableItem,
    context: Option<&RowContext>,
    index: Option<usize>,
) {
    item_menu_at(ui, app, item, context, index, None);
}

/// [`item_menu`] for a playlist row at `position`, so removing it removes
/// that copy of a song the list holds more than once.
fn item_menu_at(
    ui: &mut Ui,
    app: &mut App,
    item: &PlayableItem,
    context: Option<&RowContext>,
    index: Option<usize>,
    position: Option<u32>,
) {
    let palette = app.palette;
    let locale = app.locale;
    ui.set_min_width(220.0);
    ui.set_max_width(300.0);
    let uri = item.uri().to_string();
    let label = item.name().to_string();
    // A local file queues only on this computer's player (#1002).
    let queueable = app.can_queue(&uri);
    if menu_item_enabled(
        ui,
        &palette,
        Some(Icon::SkipForward),
        &gettext(locale, "Play next"),
        app.queue_locally_reorderable() && queueable,
    ) {
        app.actions.push(Action::PlayNext {
            items: vec![item.clone()],
        });
    }
    if menu_item_enabled(
        ui,
        &palette,
        Some(Icon::ListEnd),
        &gettext(locale, "Add to queue"),
        queueable,
    ) {
        app.actions.push(Action::AddToQueue {
            uri: uri.clone(),
            label: label.clone(),
        });
    }
    // Only a song the user queued, and only on this computer's queue: the
    // context's rows play themselves, and no other queue can be rewritten.
    if let (Some(RowContext::Queue), Some(index)) = (context, index)
        && app.can_remove_from_queue(index)
        && menu_item(
            ui,
            &palette,
            Some(Icon::Minus),
            &gettext(locale, "Remove from queue"),
        )
    {
        app.actions.push(Action::RemoveFromQueue {
            rows: vec![(index, uri.clone())],
        });
    }
    if item.is_track() {
        let saved = app.is_saved(&uri).unwrap_or(false);
        let (icon, text) = if saved {
            (
                Icon::HeartFilled,
                gettext(locale, "Remove from Liked Songs"),
            )
        } else {
            (Icon::Heart, gettext(locale, "Save to Liked Songs"))
        };
        if menu_item(ui, &palette, Some(icon), &text) {
            app.actions.push(Action::ToggleSaved(uri.clone()));
        }
        add_to_playlist_menu(ui, app, std::slice::from_ref(item));
    } else if menu_item(
        ui,
        &palette,
        Some(Icon::Bookmark),
        &gettext(locale, "Save episode"),
    ) {
        app.actions.push(Action::ToggleSaved(uri.clone()));
    }
    // Removal names the row's song and position, so it stays available on
    // a sorted or filtered view. Moves are positional, so they stay on the unsorted
    // context only, where screen positions match server positions.
    let editable = match context {
        Some(RowContext::Context {
            editable_playlist: Some((playlist_id, _)),
            ..
        }) => Some((playlist_id, true)),
        Some(RowContext::View {
            editable_playlist: Some((playlist_id, _)),
            ..
        }) => Some((playlist_id, false)),
        _ => None,
    };
    if let Some((playlist_id, can_move)) = editable {
        if can_move && let Some(index) = index {
            if index > 0
                && menu_item(
                    ui,
                    &palette,
                    Some(Icon::ChevronUp),
                    &gettext(locale, "Move up"),
                )
            {
                app.actions.push(Action::MoveInPlaylist {
                    playlist_id: playlist_id.clone(),
                    from: index as u32,
                    to: index as u32 - 1,
                    uri: item.uri().to_string(),
                });
            }
            if menu_item(
                ui,
                &palette,
                Some(Icon::ChevronDown),
                &gettext(locale, "Move down"),
            ) {
                app.actions.push(Action::MoveInPlaylist {
                    playlist_id: playlist_id.clone(),
                    from: index as u32,
                    to: index as u32 + 2,
                    uri: item.uri().to_string(),
                });
            }
        }
        if menu_item(
            ui,
            &palette,
            Some(Icon::Minus),
            &gettext(locale, "Remove from this playlist"),
        ) {
            app.actions.push(Action::RemoveFromPlaylist {
                playlist_id: playlist_id.clone(),
                uris: vec![uri.clone()],
                positions: position.into_iter().collect(),
            });
        }
    }
    // Spotify's own mixes hide a song for this listener without removing
    // it from anyone's copy (#779).
    let hide_in = match context {
        Some(RowContext::Context { uri, .. }) => Some(uri),
        Some(RowContext::View { context_uri, .. }) => Some(context_uri),
        _ => None,
    }
    .filter(|playlist| item.is_track() && app.can_hide_in(playlist))
    .cloned();
    if let Some(playlist_uri) = hide_in {
        let hidden = app.hidden_in(&playlist_uri, &uri);
        let (icon, text) = if hidden {
            (Icon::Eye, gettext(locale, "Show in this playlist"))
        } else {
            (Icon::EyeOff, gettext(locale, "Hide in this playlist"))
        };
        if menu_item(ui, &palette, Some(icon), &text) {
            app.actions.push(Action::SetHiddenInPlaylist {
                playlist_uri,
                track_uri: uri.clone(),
                hidden: !hidden,
            });
        }
    }
    menu_separator(ui, &palette);
    match item {
        PlayableItem::Track(track) => {
            if app.settings.menu_items.radio
                && menu_item(
                    ui,
                    &palette,
                    Some(Icon::Radio),
                    &gettext(locale, "Go to song radio"),
                )
            {
                app.actions.push(Action::OpenSongRadio {
                    uri: uri.clone(),
                    track: Box::new(track.clone()),
                });
            }
            let artists: Vec<&ArtistRef> = track
                .artists
                .iter()
                .filter(|artist| artist.id.is_some())
                .collect();
            if artists.len() == 1 {
                if menu_item(
                    ui,
                    &palette,
                    Some(Icon::User),
                    &gettext(locale, "Go to artist"),
                ) {
                    app.actions.push(Action::Open(Page::Artist(
                        artists[0].id.clone().unwrap_or_default(),
                    )));
                }
            } else if artists.len() > 1 {
                let label = gettext(locale, "Go to artist");
                menu_submenu(ui, &palette, Some(Icon::User), &label, |ui| {
                    ui.set_min_width(200.0);
                    for artist in &artists {
                        if menu_item(ui, &palette, Some(Icon::User), &artist.shown_name()) {
                            app.actions.push(Action::Open(Page::Artist(
                                artist.id.clone().unwrap_or_default(),
                            )));
                        }
                    }
                });
            }
            if let Some(album) = &track.album
                && !album.id.is_empty()
                && menu_item(
                    ui,
                    &palette,
                    Some(Icon::Disc),
                    &gettext(locale, "Go to album"),
                )
            {
                app.actions
                    .push(Action::Open(Page::Album(album.id.clone())));
            }
        }
        PlayableItem::Episode(episode) => {
            if let Some(show) = &episode.show
                && menu_item(
                    ui,
                    &palette,
                    Some(Icon::Mic),
                    &gettext(locale, "Go to podcast"),
                )
            {
                app.actions.push(Action::Open(Page::Show(show.id.clone())));
            }
        }
    }
    menu_separator(ui, &palette);
    if menu_item(
        ui,
        &palette,
        Some(Icon::Copy),
        &gettext(locale, "Copy link"),
    ) {
        app.actions.push(Action::CopyLink(uri.clone()));
    }
    if let PlayableItem::Track(track) = item {
        // What is copied is what is shown: with Vacuum on, its stand-ins.
        let title = track.shown_name().into_owned();
        let artists = track.shown_artist_names();
        let has_title = !title.is_empty();
        let has_artists = !artists.is_empty();
        if has_title || has_artists {
            menu_submenu(
                ui,
                &palette,
                Some(Icon::Copy),
                &gettext(locale, "Copy details"),
                |ui| {
                    ui.set_min_width(200.0);
                    ui.set_max_width(300.0);
                    if has_title && menu_item(ui, &palette, None, &gettext(locale, "Song title")) {
                        app.actions.push(Action::CopyText(title.clone()));
                    }
                    if has_artists && menu_item(ui, &palette, None, &gettext(locale, "Artist")) {
                        app.actions.push(Action::CopyText(artists.clone()));
                    }
                    if has_title
                        && has_artists
                        && menu_item(
                            ui,
                            &palette,
                            None,
                            &gettext(locale, "Artist and song title"),
                        )
                    {
                        app.actions
                            .push(Action::CopyText(format!("{artists} - {title}")));
                    }
                },
            );
        }
    }
    if app.settings.menu_items.open_in_spotify
        && menu_item(
            ui,
            &palette,
            Some(Icon::ExternalLink),
            &gettext(locale, "Open in Spotify"),
        )
    {
        app.actions.push(Action::OpenInSpotify(uri));
    }
}

/// Menu for a context (playlist, album, artist, show).
pub fn context_menu_items(
    ui: &mut Ui,
    app: &mut App,
    uri: &str,
    name: &str,
    owned_playlist: Option<&Playlist>,
) {
    menu_items_for(ui, app, uri, name, owned_playlist, true);
}

/// The menu item that shows `page` in the Library's pane, beside the page in
/// the middle; none where it is there already, or where a phone's Settings
/// hide that pane.
pub(crate) fn open_in_library_pane_item(ui: &mut Ui, app: &mut App, page: &Page) {
    if !app.phone {
        open_in_pane_items(ui, app, page);
        return;
    }
    if app.library_pane_fits(page)
        && app.library_pane_page() != Some(page)
        && !super::phone::panes::hides(app, crate::settings::SidePanel::Library)
        && menu_item(
            ui,
            &app.palette,
            Some(Icon::PanelLeft),
            // Translators: Menu item of a playlist, album, artist or podcast: shows it in pane 2, beside pane 1.
            &gettext(app.locale, "Open in pane 2"),
        )
    {
        app.actions.push(Action::OpenInLibraryPane(page.clone()));
    }
    open_in_new_pane_item(ui, app, page);
}

/// The desktop's menu items that open `page`: here, in each other pane by
/// its number, and in a new pane.
fn open_in_pane_items(ui: &mut Ui, app: &mut App, page: &Page) {
    use crate::model::Pane;
    let here = match app.drawing_extra_pane() {
        Some(index) => Pane::Extra(index),
        None if app.drawing_library_pane() => Pane::Library,
        None => app.current_pane(),
    };
    let fits = |pane: Pane| match pane {
        Pane::Middle => true,
        Pane::Library => app.library_pane_fits(page),
        Pane::Extra(_) => *page != Page::Library,
    };
    let mut panes: Vec<Pane> = app
        .shown_panes()
        .into_iter()
        .filter(|pane| *pane != here && fits(*pane))
        .collect();
    // With the Library's pane hidden, it opens to show the page.
    if !panes.contains(&Pane::Library) && here != Pane::Library && fits(Pane::Library) {
        panes.push(Pane::Library);
    }
    panes.sort_by_key(|pane| pane.number());
    let palette = app.palette;
    let locale = app.locale;
    // Translators: Menu item of a playlist, album, artist or podcast: opens it in the pane the menu was opened in, in place of what that pane shows.
    if menu_item(
        ui,
        &palette,
        Some(Icon::ArrowRight),
        &gettext(locale, "Open here"),
    ) {
        app.actions.push(Action::OpenInPane {
            pane: here,
            page: page.clone(),
        });
    }
    for pane in panes {
        // Translators: Menu item of a playlist, album, artist or podcast: shows it in the pane with that number. {number} is 1, 2, 3 and on.
        let label = gettext(locale, "Open in pane {number}")
            .replace("{number}", &pane.number().to_string());
        let icon = if pane.number() < here.number() {
            Icon::PanelLeft
        } else {
            Icon::PanelRight
        };
        if menu_item(ui, &palette, Some(icon), &label) {
            app.actions.push(Action::OpenInPane {
                pane,
                page: page.clone(),
            });
        }
    }
    open_in_new_pane_item(ui, app, page);
}

/// The menu item that shows `page` in a pane of its own after the others,
/// with more panes on.
pub(crate) fn open_in_new_pane_item(ui: &mut Ui, app: &mut App, page: &Page) {
    if app.settings.more_panes
        && !app.phone
        && *page != Page::Library
        && menu_item(
            ui,
            &app.palette,
            Some(Icon::PanelRight),
            // Translators: Menu item of a playlist, album, artist or podcast: shows it in a pane of its own, beside the others.
            &gettext(app.locale, "Open in a new pane"),
        )
    {
        app.actions.push(Action::OpenInNewPane(page.clone()));
    }
}

/// The menu of a playlist, album, artist or show. With `library_rows`, one
/// in the Library also offers what its row there does: Move to folder and
/// Pin; the Library's own rows add those themselves.
pub(crate) fn menu_items_for(
    ui: &mut Ui,
    app: &mut App,
    uri: &str,
    name: &str,
    owned_playlist: Option<&Playlist>,
    library_rows: bool,
) {
    let palette = app.palette;
    let locale = app.locale;
    ui.set_min_width(200.0);
    ui.set_max_width(300.0);
    let kind = util::uri_kind(uri).unwrap_or("");
    if menu_item(ui, &palette, Some(Icon::Play), &gettext(locale, "Play")) {
        app.actions.push(Action::PlayContext {
            uri: uri.to_string(),
            offset_uri: None,
            offset_index: None,
        });
    }
    if kind != "artist"
        && menu_item(
            ui,
            &palette,
            Some(Icon::Shuffle),
            &gettext(locale, "Shuffle play"),
        )
    {
        app.actions.push(Action::ShufflePlay(uri.to_string()));
    }
    if (kind == "playlist" || kind == "album" || uri.ends_with(":collection"))
        && menu_item(
            ui,
            &palette,
            Some(Icon::Gamepad),
            &gettext(locale, "Guessing game"),
        )
    {
        app.actions.push(Action::OpenGame(Some(uri.to_string())));
    }
    if kind == "album"
        && menu_item(
            ui,
            &palette,
            Some(Icon::ListEnd),
            &gettext(locale, "Add to queue"),
        )
    {
        app.actions.push(Action::AddToQueue {
            uri: uri.to_string(),
            label: name.to_string(),
        });
    }
    // Every song of this album, added to a playlist (28 Dec 2026).
    if kind == "album"
        && let Some(id) = uri.strip_prefix("spotify:album:")
    {
        add_to_playlist_menu_for(ui, app, Adding::Album { id, name });
    }
    // Every song of this playlist, added to another one, as in Spotify.
    if kind == "playlist"
        && let Some(id) = uri.strip_prefix("spotify:playlist:")
    {
        add_to_playlist_menu_for(ui, app, Adding::Playlist(id));
    }
    let saved = app.is_saved(uri).unwrap_or(false);
    let (icon, text) = match (kind, saved) {
        ("artist", true) => (Icon::CircleX, pgettext(locale, "artist", "Unfollow")),
        ("artist", false) => (Icon::CirclePlus, pgettext(locale, "artist", "Follow")),
        (_, true) => (Icon::CircleX, gettext(locale, "Remove from Your Library")),
        (_, false) => (Icon::CirclePlus, gettext(locale, "Add to Your Library")),
    };
    if owned_playlist.is_none() && menu_item(ui, &palette, Some(icon), &text) {
        app.actions.push(Action::ToggleSaved(uri.to_string()));
    }
    if let Some(playlist) = owned_playlist {
        if menu_item(
            ui,
            &palette,
            Some(Icon::Pencil),
            &gettext(locale, "Edit details"),
        ) {
            app.actions.push(Action::ShowDialog(Dialog::EditPlaylist {
                cover: Default::default(),
                id: playlist.id.clone(),
                name: playlist.name.clone(),
                description: playlist
                    .description
                    .clone()
                    .map(|d| util::strip_html(&d))
                    .unwrap_or_default(),
                public: playlist.public,
            }));
        }
        if menu_item(ui, &palette, Some(Icon::Trash), &gettext(locale, "Delete")) {
            app.actions
                .push(Action::ShowDialog(Dialog::ConfirmDeletePlaylist {
                    id: playlist.id.clone(),
                    name: playlist.name.clone(),
                    owned: true,
                }));
        }
    }
    menu_separator(ui, &palette);
    let radio = match kind {
        "playlist" => Some(gettext(locale, "Go to playlist radio")),
        "album" => Some(gettext(locale, "Go to album radio")),
        "artist" => Some(gettext(locale, "Go to artist radio")),
        _ => None,
    };
    if let Some(label) = radio
        && app.settings.menu_items.radio
        && util::station_uri(uri).is_some()
        && menu_item(ui, &palette, Some(Icon::Radio), &label)
    {
        app.actions.push(Action::Open(Page::Radio(uri.to_string())));
    }
    if let Some(page) = Page::from_uri(uri) {
        open_in_library_pane_item(ui, app, &page);
    }
    if library_rows && super::sidebar::in_library(app, uri) {
        super::sidebar::library_row_items(app, ui, uri, uri);
    }
    if menu_item(
        ui,
        &palette,
        Some(Icon::Copy),
        &gettext(locale, "Copy link"),
    ) {
        app.actions.push(Action::CopyLink(uri.to_string()));
    }
    if app.settings.menu_items.open_in_spotify
        && menu_item(
            ui,
            &palette,
            Some(Icon::ExternalLink),
            &gettext(locale, "Open in Spotify"),
        )
    {
        app.actions.push(Action::OpenInSpotify(uri.to_string()));
    }
}

/// Whether a row can start playback through Spotify. Unknown availability
/// remains playable, while local files and missing entries cannot be requested.
pub(crate) fn row_playable(item: &PlayableItem) -> bool {
    !item.uri().is_empty()
        && !item.uri().starts_with("spotify:local:")
        && !matches!(item, PlayableItem::Track(track)
            if track.is_local || track.is_playable == Some(false))
}

/// Describes one row of a track table.
pub struct TrackRow<'a> {
    pub index: usize,
    pub number: Option<usize>,
    pub item: &'a PlayableItem,
    pub context: &'a RowContext,
    pub show_cover: bool,
    pub show_album: bool,
    pub added_at: Option<&'a str>,
    /// Who put the song here, on playlists made together.
    pub added_by: Option<&'a str>,
    pub show_added_by: bool,
    /// Spotify's play count for the song, on album pages and an artist's
    /// popular songs once the counts arrived.
    pub show_plays: bool,
    pub compact: bool,
    /// One line for the name and the artists in a shorter row without the
    /// cover: the compact track list. `compact` stays the queue's narrow row.
    pub thin: bool,
    /// Vertical offset while rows part around the slot a dragged row
    /// would land in; 0.0 everywhere else.
    pub shift: f32,
    /// Whether this row is one of the picked-out ones.
    pub picked: bool,
    /// Every picked-out song in this table, in the order they sit in it, so
    /// the menu can update a destination playlist before Spotify answers.
    /// Empty where a list does not offer picking.
    pub picked_songs: &'a [PlayableItem],
    /// Whether this list offers picking. On a touch screen, with no Ctrl
    /// to click with, the row's long-press menu then offers Select.
    pub pickable: bool,
    /// The playlist position of each of `picked_songs`, when the list is a
    /// playlist that knows them; empty otherwise.
    pub picked_positions: &'a [u32],
    /// This row's position in its playlist, whatever the view's order.
    pub position: Option<u32>,
    /// A change to this row that Spotify has not confirmed, or refused.
    pub sync: Option<crate::model::RowSync>,
    /// In Recents, the times of the plays of this song just before this
    /// one, folded into its row: shown as a count, listed on hover.
    pub repeats: &'a [String],
}

/// The count of a Recents row's plays, as ×3, before its title, where a
/// narrow panel still shows it; hovered, it lists when each was played.
fn repeats_badge(ui: &mut Ui, app: &App, palette: &Palette, repeats: &[String]) {
    if repeats.is_empty() {
        return;
    }
    let count = repeats.len() + 1;
    let response = theme::text(
        ui,
        format!("×{count}"),
        theme::medium(12.5),
        palette.accent,
    );
    let now = jiff::Timestamp::now();
    let times: Vec<String> = repeats
        .iter()
        .filter(|at| !at.is_empty())
        .map(|at| util::format_relative_date(app.locale, at, now))
        .collect();
    let label = gettext(
        app.locale,
        // Translators: Hovering the count of a song played several times in a row in Recents. {count} is how many times in all; when each was played follows, one per line.
        "Plays in a row: {count}",
    )
    .replace("{count}", &count.to_string());
    response.on_hover_text(format!("{label}\n{}", times.join("\n")));
}

/// Draw each credited artist separately so its Spotify id remains clickable.
pub(crate) fn artist_links(
    ui: &mut Ui,
    app: &mut App,
    artists: &[ArtistRef],
    font: egui::FontId,
    color: Color32,
) -> bool {
    let spacing = ui.spacing().item_spacing;
    let mut clicked = false;
    ui.spacing_mut().item_spacing.x = 0.0;
    for (index, artist) in artists.iter().enumerate() {
        if index > 0 {
            theme::text(ui, ", ", font.clone(), color);
        }
        // egui advances the cursor with the spacing of the widget just
        // drawn. The final artist needs the surrounding gap before the
        // next metadata separator, while commas between artists stay snug.
        if index + 1 == artists.len() {
            ui.spacing_mut().item_spacing = spacing;
        }
        if let Some(id) = &artist.id {
            if theme::link(ui, artist.shown_name(), font.clone(), color).clicked() {
                app.actions.push(Action::Open(Page::Artist(id.clone())));
                clicked = true;
            }
        } else {
            theme::text(ui, artist.shown_name(), font.clone(), color);
        }
    }
    ui.spacing_mut().item_spacing = spacing;
    clicked
}

/// Column widths of the track table, computed from the available width.
struct Columns {
    number: f32,
    cover: f32,
    album: f32,
    added_by: f32,
    added: f32,
    plays: f32,
    heart: f32,
    duration: f32,
    more: f32,
}

/// The play count column's width, in rows and in the header alike.
const PLAYS_WIDTH: f32 = 120.0;

/// Whether a list `width` wide has room for play counts.
fn plays_fit(width: f32) -> bool {
    width > 560.0
}

/// Below this width a row with a cover shows the cover alone: squeezed
/// that far, a title and its artists would only be cut to a letter or two.
pub(crate) const COVERS_ONLY_BELOW: f32 = 150.0;

fn columns(width: f32, row: &TrackRow<'_>) -> Columns {
    if row.show_cover && width < COVERS_ONLY_BELOW {
        return Columns {
            number: 0.0,
            cover: if row.compact { 44.0 } else { 52.0 },
            album: 0.0,
            added_by: 0.0,
            added: 0.0,
            plays: 0.0,
            heart: 0.0,
            duration: 0.0,
            more: 0.0,
        };
    }
    let extra_wide = width > 920.0;
    let wide = width > 760.0;
    let medium = width > 560.0;
    Columns {
        number: if row.compact { 0.0 } else { 44.0 },
        cover: if row.show_cover {
            if row.compact { 44.0 } else { 52.0 }
        } else {
            0.0
        },
        album: if row.show_album && medium {
            (width * 0.28).clamp(140.0, 360.0)
        } else {
            0.0
        },
        added_by: if row.show_added_by && extra_wide {
            130.0
        } else {
            0.0
        },
        added: if row.added_at.is_some() && wide {
            120.0
        } else {
            0.0
        },
        plays: if row.show_plays && !row.compact && plays_fit(width) {
            PLAYS_WIDTH
        } else {
            0.0
        },
        heart: if row.compact { 0.0 } else { 36.0 },
        duration: if row.compact { 44.0 } else { 56.0 },
        more: if row.compact { 0.0 } else { 36.0 },
    }
}

/// Draws one song in a list.
///
/// Returns the selection behavior for a row-body click. The caller supplies
/// the display index because sorting and filtering change row positions.
pub fn track_row(ui: &mut Ui, app: &mut App, row: TrackRow<'_>) -> Option<RowPick> {
    track_row_response(ui, app, row).1
}

/// Also exposes the row body so a collection can navigate between whole songs.
/// A song on its way into or out of a playlist is dimmed until Spotify
/// answers.
pub(crate) fn track_row_response(
    ui: &mut Ui,
    app: &mut App,
    row: TrackRow<'_>,
) -> (egui::Response, Option<RowPick>) {
    use crate::model::RowSync;
    // The opacity is put back rather than scoped, so the row keeps its id.
    let opacity = ui.opacity();
    if matches!(row.sync, Some(RowSync::Waiting | RowSync::Removing)) {
        ui.multiply_opacity(0.5);
    }
    let answer = track_row_body(ui, app, row);
    ui.set_opacity(opacity);
    answer
}

fn track_row_body(
    ui: &mut Ui,
    app: &mut App,
    row: TrackRow<'_>,
) -> (egui::Response, Option<RowPick>) {
    // Virtual lists reuse the visible slots as they scroll. Keep focus and
    // accessibility actions attached to the song and its occurrence instead.
    // Now playing and Next up can both contain the same song at index zero.
    // Their actions have different meanings, so they must not share an ID.
    let id = ui.unique_id().with((
        "track-row",
        std::mem::discriminant(row.context),
        row.item.uri(),
        // Playback can omit unavailable rows; the displayed occurrence keeps
        // a distinct identity even when playback positions are compacted.
        row.number
            .map(|number| number.saturating_sub(1))
            .unwrap_or(row.index),
    ));
    ui.scope_builder(UiBuilder::new().id(id), |ui| {
        track_row_contents(ui, app, row)
    })
    .inner
}

fn track_row_contents(
    ui: &mut Ui,
    app: &mut App,
    row: TrackRow<'_>,
) -> (egui::Response, Option<RowPick>) {
    let palette = app.palette;
    let row_height = if row.thin {
        theme::THIN_ROW_HEIGHT
    } else if row.compact {
        theme::COMPACT_ROW_HEIGHT
    } else {
        theme::ROW_HEIGHT
    };
    let width = ui.available_width();
    let (rect, response) = ui.allocate_exact_size(vec2(width, row_height), row_sense());
    let rect = rect.translate(vec2(0.0, row.shift));
    let unavailable = !app.row_playable(row.item);
    response.widget_info(|| {
        egui::WidgetInfo::selected(
            egui::WidgetType::Button,
            ui.is_enabled() && !unavailable,
            row.picked,
            gettext(
                app.locale,
                // Translators: {title} is a song or episode name, {subtitle} its artists or podcast.
                "Play {title}, {subtitle}",
            )
            .replace("{title}", &row.item.shown_name())
            .replace("{subtitle}", &row.item.shown_subtitle()),
        )
    });
    if response.gained_focus() {
        response.scroll_to_me(None);
    }
    if !ui.is_rect_visible(rect) && !response.has_focus() && !response.clicked() {
        return (response, None);
    }
    // Start a sidebar drag only after egui's drag threshold.
    if ui.is_enabled()
        && row.item.is_track()
        && response.drag_started_by(egui::PointerButton::Primary)
    {
        let items = dragged_items(row.item, row.picked, row.picked_songs);
        let source_playlist = match row.context {
            RowContext::Context {
                editable_playlist: Some((id, _)),
                ..
            } => Some(id.clone()),
            _ => None,
        };
        // Keep the source index for moves within an editable playlist, or
        // within the manually queued section while it can be rewritten.
        let from = (items.len() == 1)
            .then(|| match row.context {
                RowContext::Context {
                    editable_playlist: Some((id, _)),
                    ..
                } => Some((id.clone(), row.index as u32)),
                RowContext::Queue
                    if row.index < app.queued_rows_len() && app.queue_locally_reorderable() =>
                {
                    Some(("queue".to_string(), row.index as u32))
                }
                _ => None,
            })
            .flatten();
        let preview = items.first().unwrap_or(row.item);
        egui::DragAndDrop::set_payload(
            ui.ctx(),
            DragTrack {
                title: preview.shown_name().into_owned(),
                image: app.item_image(preview, 64),
                items,
                from,
                source_playlist,
            },
        );
    }
    // The song playing now takes the accent colour in every list that
    // holds it, each copy, under any of its ids. The moving bars are only
    // where it really plays from: a queue row is a position, not the song
    // itself (a repeat wrapping around, a song queued twice), and a song
    // started from one of its copies in a list plays from that copy alone.
    let played_copy = app.row_is_played_copy(row.context, row.index, row.item.uri());
    let is_current = app.is_current_recording(row.item.uri());
    let pending = played_copy && app.play_pending(row.item.uri());
    let playing = is_current
        && played_copy
        && !matches!(row.context, RowContext::Queue)
        && app.believed_playing();
    let hovered = ui.is_enabled() && (ui.rect_contains_pointer(rect) || response.has_focus());
    if row.picked {
        // Keep the existing translucent selection, using a neutral palette
        // color so selecting a song does not mark it as playing.
        ui.painter().rect_filled(
            rect,
            CornerRadius::same(6),
            palette
                .secondary
                .gamma_multiply(if hovered { 0.30 } else { 0.20 }),
        );
    } else if hovered {
        ui.painter().rect_filled(
            rect,
            CornerRadius::same(6),
            palette
                .surface_hover
                .gamma_multiply(if palette.dark { 0.7 } else { 1.0 }),
        );
    }
    // The row highlight also shows keyboard focus. Do not add an outline
    // when a mouse click gives the row focus for arrow-key navigation.
    let cols = columns(width, &row);
    let painter = ui.painter().clone();
    let mut x = rect.left() + 8.0;

    // Number / play.
    if cols.number > 0.0 {
        let cell = Rect::from_min_size(pos2(x, rect.top()), vec2(cols.number, row_height));
        if pending {
            let mut child = ui.new_child(
                UiBuilder::new()
                    .max_rect(cell)
                    .layout(Layout::centered_and_justified(egui::Direction::LeftToRight)),
            );
            theme::spinner(&mut child, 16.0, palette.accent);
        } else if hovered && !unavailable {
            let icon = if playing {
                Icon::PauseFilled
            } else {
                Icon::PlayFilled
            };
            theme::paint_icon(ui, icon, cell, 14.0, palette.text);
        } else if playing {
            theme::paint_icon(ui, Icon::AudioLines, cell, 16.0, palette.accent);
        } else {
            let color = if is_current {
                palette.accent
            } else {
                palette.secondary
            };
            let label = row.number.unwrap_or(row.index + 1).to_string();
            painter.text(
                cell.center(),
                egui::Align2::CENTER_CENTER,
                label,
                theme::regular(14.0),
                color,
            );
        }
        x += cols.number;
    }
    // Cover.
    if cols.cover > 0.0 {
        let size = if row.compact { 36.0 } else { 40.0 };
        let cover_rect = Rect::from_center_size(
            pos2(x + size / 2.0 + 2.0, rect.center().y),
            Vec2::splat(size),
        );
        paint_cover(
            ui,
            &palette,
            app.item_image(row.item, app.art_px(size)).as_deref(),
            cover_rect,
            4.0,
            if row.item.is_track() {
                Icon::Music
            } else {
                Icon::Mic
            },
            Some(app.backend.art()),
        );
        // Without a number column the cover carries the play control:
        // hover shows it, a click uses it, and what plays shows there.
        if cols.number == 0.0 {
            let scrim = |alpha: u8| {
                painter.rect_filled(
                    cover_rect,
                    CornerRadius::same(4),
                    Color32::from_black_alpha(alpha),
                );
            };
            if pending {
                scrim(140);
                let mut child = ui.new_child(
                    UiBuilder::new()
                        .max_rect(cover_rect)
                        .layout(Layout::centered_and_justified(egui::Direction::LeftToRight)),
                );
                theme::spinner(&mut child, 16.0, Color32::WHITE);
            } else if hovered && !unavailable {
                scrim(140);
                let icon = if playing {
                    Icon::PauseFilled
                } else {
                    Icon::PlayFilled
                };
                theme::paint_icon(ui, icon, cover_rect, 16.0, Color32::WHITE);
            } else if playing {
                scrim(110);
                theme::paint_icon(ui, Icon::AudioLines, cover_rect, 16.0, palette.accent);
            }
        }
        x += cols.cover;
    }
    let right_fixed = cols.heart + cols.duration + cols.more + 8.0;
    let text_right =
        rect.right() - right_fixed - cols.plays - cols.added - cols.added_by - cols.album;
    let title_rect = Rect::from_min_max(
        pos2(x, rect.top()),
        pos2((text_right - 12.0).max(x), rect.bottom()),
    );

    // Title and artists.
    let title_color = if unavailable {
        palette.dim
    } else if is_current {
        palette.accent
    } else {
        palette.text
    };
    let subtitle_color = if hovered {
        palette.text
    } else {
        palette.secondary
    };
    if row.thin {
        let mut child = ui.new_child(
            UiBuilder::new()
                .max_rect(title_rect)
                .layout(Layout::left_to_right(Align::Center)),
        );
        child.set_clip_rect(title_rect.intersect(ui.clip_rect()));
        child.spacing_mut().item_spacing = vec2(6.0, 0.0);
        if let Some(sync) = &row.sync {
            sync_badge(
                &mut child,
                &palette,
                app.locale,
                app.settings.show_change_signs,
                sync,
            );
        }
        repeats_badge(&mut child, app, &palette, row.repeats);
        theme::text(
            &mut child,
            row.item.shown_name(),
            theme::medium(14.0),
            title_color,
        );
        match row.item {
            PlayableItem::Track(track) => {
                if track.explicit {
                    explicit_badge(&mut child, &palette);
                }
                theme::text(
                    &mut child,
                    "•",
                    theme::regular(12.0),
                    palette.secondary.gamma_multiply(0.6),
                );
                artist_links(
                    &mut child,
                    app,
                    &track.artists,
                    theme::regular(13.0),
                    subtitle_color,
                );
                if let Some(added) = row.added_at.filter(|a| !a.starts_with("1970-01-01"))
                    && cols.added == 0.0
                {
                    let now = jiff::Timestamp::now();
                    let label = util::format_relative_date(app.locale, added, now);
                    theme::text(
                        &mut child,
                        "•",
                        theme::regular(12.0),
                        palette.secondary.gamma_multiply(0.6),
                    );
                    theme::text(&mut child, &label, theme::regular(12.0), palette.secondary);
                    if util::is_relative_date(added, now) {
                        ui.ctx()
                            .request_repaint_after(std::time::Duration::from_secs(1));
                    }
                }
            }
            PlayableItem::Episode(episode) => {
                let subtitle = episode
                    .show
                    .as_ref()
                    .map(|show| show.shown_name().into_owned())
                    .unwrap_or_default();
                if !subtitle.is_empty() {
                    theme::text(
                        &mut child,
                        "•",
                        theme::regular(12.0),
                        palette.secondary.gamma_multiply(0.6),
                    );
                    let show_id = episode.show.as_ref().map(|show| show.id.clone());
                    let response =
                        theme::link(&mut child, subtitle, theme::regular(13.0), subtitle_color);
                    if response.clicked()
                        && let Some(id) = show_id
                    {
                        app.actions.push(Action::Open(Page::Show(id)));
                    }
                }
                if let Some(added) = row.added_at.filter(|a| !a.starts_with("1970-01-01"))
                    && cols.added == 0.0
                {
                    theme::text(
                        &mut child,
                        "•",
                        theme::regular(12.0),
                        palette.secondary.gamma_multiply(0.6),
                    );
                    let now = jiff::Timestamp::now();
                    let label = util::format_relative_date(app.locale, added, now);
                    theme::text(&mut child, &label, theme::regular(12.0), palette.secondary);
                    if util::is_relative_date(added, now) {
                        ui.ctx()
                            .request_repaint_after(std::time::Duration::from_secs(1));
                    }
                }
            }
        }
    } else {
        let mut child = ui.new_child(
            UiBuilder::new()
                .max_rect(title_rect)
                .layout(Layout::top_down(Align::LEFT)),
        );
        child.set_clip_rect(title_rect.intersect(ui.clip_rect()));
        child.spacing_mut().item_spacing = vec2(6.0, 1.0);
        child.spacing_mut().interact_size.y = 16.0;
        let vertical_pad = ((row_height - 37.0) / 2.0).max(4.0);
        child.add_space(vertical_pad);
        child.horizontal(|ui| {
            ui.set_max_width(title_rect.width());
            if let Some(sync) = &row.sync {
                sync_badge(
                    ui,
                    &palette,
                    app.locale,
                    app.settings.show_change_signs,
                    sync,
                );
            }
            repeats_badge(ui, app, &palette, row.repeats);
            theme::text(ui, row.item.shown_name(), theme::medium(14.5), title_color);
        });
        child.horizontal(|ui| {
            ui.set_max_width(title_rect.width());
            match row.item {
                PlayableItem::Track(track) => {
                    if track.explicit {
                        explicit_badge(ui, &palette);
                    }
                    artist_links(
                        ui,
                        app,
                        &track.artists,
                        theme::regular(12.5),
                        subtitle_color,
                    );
                    if let Some(added) = row.added_at.filter(|a| !a.starts_with("1970-01-01"))
                        && cols.added == 0.0
                    {
                        theme::text(
                            ui,
                            "•",
                            theme::regular(12.0),
                            palette.secondary.gamma_multiply(0.6),
                        );
                        let now = jiff::Timestamp::now();
                        let label = util::format_relative_date(app.locale, added, now);
                        theme::text(ui, &label, theme::regular(12.0), palette.secondary);
                        if util::is_relative_date(added, now) {
                            ui.ctx()
                                .request_repaint_after(std::time::Duration::from_secs(1));
                        }
                    }
                }
                PlayableItem::Episode(episode) => {
                    let subtitle = episode
                        .show
                        .as_ref()
                        .map(|show| show.shown_name().into_owned())
                        .unwrap_or_default();
                    let show_id = episode.show.as_ref().map(|show| show.id.clone());
                    let response = theme::link(ui, subtitle, theme::regular(12.5), subtitle_color);
                    if response.clicked()
                        && let Some(id) = show_id
                    {
                        app.actions.push(Action::Open(Page::Show(id)));
                    }
                    if let Some(added) = row.added_at.filter(|a| !a.starts_with("1970-01-01"))
                        && cols.added == 0.0
                    {
                        theme::text(
                            ui,
                            "•",
                            theme::regular(12.0),
                            palette.secondary.gamma_multiply(0.6),
                        );
                        let now = jiff::Timestamp::now();
                        let label = util::format_relative_date(app.locale, added, now);
                        theme::text(ui, &label, theme::regular(12.0), palette.secondary);
                        if util::is_relative_date(added, now) {
                            ui.ctx()
                                .request_repaint_after(std::time::Duration::from_secs(1));
                        }
                    }
                }
            }
        });
    }
    x = text_right;

    // Album.
    if cols.album > 0.0 {
        if let PlayableItem::Track(track) = row.item
            && let Some(album) = &track.album
        {
            let album_rect = Rect::from_min_max(
                pos2(x, rect.top()),
                pos2(x + cols.album - 12.0, rect.bottom()),
            );
            let mut child = ui.new_child(
                UiBuilder::new()
                    .max_rect(album_rect)
                    .layout(Layout::left_to_right(Align::Center)),
            );
            child.set_clip_rect(album_rect.intersect(ui.clip_rect()));
            let response = theme::link(
                &mut child,
                album.shown_name().into_owned(),
                theme::regular(13.0),
                subtitle_color,
            );
            if response.clicked() && !album.id.is_empty() {
                app.actions
                    .push(Action::Open(Page::Album(album.id.clone())));
            }
        }
        x += cols.album;
    }
    // Added by.
    if cols.added_by > 0.0 {
        if let Some(adder) = row.added_by {
            let cell = Rect::from_min_max(
                pos2(x, rect.top()),
                pos2(x + cols.added_by - 12.0, rect.bottom()),
            );
            let clipped = painter.with_clip_rect(cell.intersect(ui.clip_rect()));
            crate::bidi::paint_line(
                &clipped,
                cell.left(),
                cell.right(),
                cell.center().y,
                &crate::vacuum::gate::user(None, adder),
                theme::regular(13.0),
                palette.secondary,
            );
        }
        x += cols.added_by;
    }
    // Date added.
    if cols.added > 0.0 {
        // Spotify stamps the epoch on dates it never recorded; an empty
        // cell is truer than January 1970.
        if let Some(added) = row
            .added_at
            .filter(|added| !added.starts_with("1970-01-01"))
        {
            let cell = Rect::from_min_size(pos2(x, rect.top()), vec2(cols.added, row_height));
            let now = jiff::Timestamp::now();
            let label = util::format_relative_date(app.locale, added, now);
            painter.text(
                pos2(cell.left(), cell.center().y),
                egui::Align2::LEFT_CENTER,
                &label,
                theme::regular(13.0),
                palette.secondary,
            );
            // Relative labels cross a boundary while the table is idle, so
            // keep the visible value in step with the clock.
            if util::is_relative_date(added, now) {
                ui.ctx()
                    .request_repaint_after(std::time::Duration::from_secs(1));
            }
        }
        x += cols.added;
    }
    // Plays.
    if cols.plays > 0.0 {
        if let Some(plays) = app.play_counts.get(row.item.uri()) {
            let cell = Rect::from_min_size(pos2(x, rect.top()), vec2(cols.plays, row_height));
            painter.text(
                pos2(cell.left(), cell.center().y),
                egui::Align2::LEFT_CENTER,
                util::format_count(*plays),
                theme::regular(13.0),
                palette.secondary,
            );
        }
        x += cols.plays;
    }

    // Heart.
    if cols.heart > 0.0 {
        let saved = app.is_saved(row.item.uri());
        let heart_rect = Rect::from_min_size(pos2(x, rect.top()), vec2(cols.heart, row_height));
        if row.item.is_track() {
            let mut child = ui.new_child(
                UiBuilder::new()
                    .max_rect(heart_rect)
                    .layout(Layout::centered_and_justified(egui::Direction::LeftToRight)),
            );
            if !hovered
                && saved != Some(true)
                && !child.memory(|memory| memory.has_focus(child.next_auto_id()))
            {
                child.set_opacity(0.0);
            }
            // A liked heart stays green under the pointer.
            let (icon, color, hover) = if saved == Some(true) {
                (Icon::HeartFilled, palette.accent, palette.accent_hover)
            } else {
                (Icon::Heart, palette.secondary, palette.text)
            };
            let tooltip = if saved == Some(true) {
                gettext(app.locale, "Remove from Liked Songs")
            } else {
                gettext(app.locale, "Save to Liked Songs")
            };
            if theme::icon_button(&mut child, icon, 16.0, color, hover, &tooltip).clicked() {
                app.actions
                    .push(Action::ToggleSaved(row.item.uri().to_string()));
            }
        }
        x += cols.heart;
    }

    // Duration.
    if cols.duration > 0.0 {
        let duration_rect =
            Rect::from_min_size(pos2(x, rect.top()), vec2(cols.duration, row_height));
        painter.text(
            pos2(duration_rect.right() - 6.0, duration_rect.center().y),
            egui::Align2::RIGHT_CENTER,
            util::format_duration_ms(row.item.duration_ms()),
            theme::regular(13.0),
            palette.secondary,
        );
    }
    x += cols.duration;

    // More.
    // The row's menu stays alive while it is open: when the button existed
    // only on a hovered row, the pointer's trip to the menu could leave
    // the row and close it before anything was clicked.
    let menu_id = ui.id().with(("row-menu", row.index));
    if cols.more > 0.0 {
        let more_rect = Rect::from_min_size(pos2(x, rect.top()), vec2(cols.more, row_height));
        let mut child = ui.new_child(
            UiBuilder::new()
                .max_rect(more_rect)
                .layout(Layout::centered_and_justified(egui::Direction::LeftToRight)),
        );
        if !hovered
            && !touch_screen()
            && !egui::Popup::is_id_open(ui.ctx(), menu_id)
            && !child.memory(|memory| memory.has_focus(child.next_auto_id()))
        {
            child.set_opacity(0.0);
        }
        let more = theme::icon_button(
            &mut child,
            Icon::Ellipsis,
            18.0,
            palette.secondary,
            palette.text,
            &gettext(app.locale, "More"),
        );
        egui::Popup::menu(&more)
            .id(menu_id)
            .frame(menu_frame(&palette))
            .show(|ui| {
                item_menu_at(
                    ui,
                    app,
                    row.item,
                    Some(row.context),
                    Some(row.index),
                    row.position,
                )
            });
    }

    // Row interactions.
    let mut pick = None;
    let accessible_click = response.clicked() && response.interact_pointer_pos().is_none();
    let touch = touch_screen();
    let any_picked = row.picked || !row.picked_songs.is_empty();
    let picking = selecting(touch, row.pickable, any_picked);
    if ui.is_enabled() && picking && response.clicked() {
        // Picking on a touch screen: a tap picks or unpicks the row, and
        // unpicking the last one ends it.
        pick = Some(RowPick::Toggle);
    } else if ui.is_enabled()
        && ((!touch && response.double_clicked()) || accessible_click)
        && !unavailable
    {
        app.actions.push(Action::PlayFromRow {
            context: row.context.clone(),
            uri: row.item.uri().to_string(),
            index: row.index as u32,
        });
    } else if ui.is_enabled() && response.clicked() && !(touch && response.double_clicked()) {
        // The cell that holds the play control: the number column when
        // there is one, the cover when there is not.
        let control = if cols.number > 0.0 {
            Some(vec2(cols.number, row_height))
        } else if cols.cover > 0.0 {
            Some(vec2(cols.cover, row_height))
        } else {
            None
        };
        let on_control = control.is_some_and(|size| {
            let control_rect = Rect::from_min_size(pos2(rect.left() + 8.0, rect.top()), size);
            response
                .interact_pointer_pos()
                .is_some_and(|pos| control_rect.contains(pos))
        });
        if on_control && !unavailable {
            // The same song in another playlist is another copy: its
            // control plays from that list, as its icon (Play) says.
            if is_current && played_copy {
                app.actions.push(Action::TogglePlay);
            } else {
                app.actions.push(Action::PlayFromRow {
                    context: row.context.clone(),
                    uri: row.item.uri().to_string(),
                    index: row.index as u32,
                });
            }
        } else if !on_control && touch {
            // On a touch screen one tap on the body plays the row, as a
            // double-click does with a mouse.
            if !unavailable {
                app.actions.push(Action::PlayFromRow {
                    context: row.context.clone(),
                    uri: row.item.uri().to_string(),
                    index: row.index as u32,
                });
            }
        } else if !on_control {
            // The body of the row, which plays nothing on a single click.
            response.request_focus();
            let modifiers = ui.input(|input| input.modifiers);
            pick = Some(if modifiers.shift {
                RowPick::Range
            } else if modifiers.command {
                RowPick::Toggle
            } else {
                RowPick::Only
            });
        }
    }
    let select = egui::Popup::context_menu(&response)
        .frame(menu_frame(&palette))
        .show(|ui| {
            // Right-clicking one of several picked rows acts on all of
            // them; on anything else it is the ordinary single-song menu,
            // including a picked row that is the only one picked.
            if row.picked && row.picked_songs.len() > 1 {
                // Every picked row shares this table's context, so one
                // editable playlist covers the whole selection, including
                // a sorted or filtered view where removal stays URI-based.
                let editable = match row.context {
                    RowContext::Context {
                        editable_playlist: Some(playlist),
                        ..
                    }
                    | RowContext::View {
                        editable_playlist: Some(playlist),
                        ..
                    } => Some(playlist),
                    _ => None,
                };
                picked_menu(ui, app, row.picked_songs, row.picked_positions, editable);
                false
            } else {
                item_menu_at(
                    ui,
                    app,
                    row.item,
                    Some(row.context),
                    Some(row.index),
                    row.position,
                );
                // Starts picking on a touch screen; taps then pick more.
                touch
                    && row.pickable
                    && !row.picked
                    && menu_item(
                        ui,
                        &palette,
                        Some(Icon::Check),
                        &gettext(app.locale, "Select"),
                    )
            }
        })
        .is_some_and(|menu| menu.inner);
    if select {
        pick = Some(RowPick::Toggle);
    }
    crate::autoscroll::row(ui, &response);
    (response, pick)
}

/// Scroll the enclosing list while a held drag approaches its visible edges.
/// Call only from a list that accepts the current payload.
pub(crate) fn scroll_during_drag(ui: &Ui) {
    let viewport = ui.clip_rect();
    let Some(pos) = ui.ctx().pointer_hover_pos() else {
        return;
    };
    if !ui.is_enabled()
        || !ui.rect_contains_pointer(viewport)
        || !ui.input(|input| input.focused && input.pointer.primary_down())
    {
        return;
    }
    let edge = 48.0_f32.min(viewport.height() / 2.0);
    if edge <= 0.0 {
        return;
    }
    let strength = if pos.y < viewport.top() + edge {
        (viewport.top() + edge - pos.y) / edge
    } else if pos.y > viewport.bottom() - edge {
        -(pos.y - viewport.bottom() + edge) / edge
    } else {
        return;
    };
    // Logical pixels per second, independent of display scale and frame rate.
    // No animation tail: moving away from the edge or dropping stops at once.
    let delta = strength * 900.0 * ui.input(|input| input.stable_dt.min(0.05));
    ui.scroll_with_delta_animation(vec2(0.0, delta), egui::style::ScrollAnimation::none());
    ui.ctx().request_repaint();
}

fn dragged_items(
    item: &PlayableItem,
    picked: bool,
    picked_songs: &[PlayableItem],
) -> Vec<PlayableItem> {
    if picked && !picked_songs.is_empty() {
        picked_songs.to_vec()
    } else {
        vec![item.clone()]
    }
}

fn drag_label(locale: Locale, track: &DragTrack) -> String {
    match track.items.as_slice() {
        [] => track.title.clone(),
        [item] => item.shown_name().into_owned(),
        [first, rest @ ..] => ngettext(
            locale,
            // Translators: The label beside the pointer while songs are dragged. {name} is the first song's name and {count} how many more songs are dragged with it.
            "{name} + {count} more",
            "{name} + {count} more",
            rest.len() as u32,
        )
        .replace("{name}", &first.shown_name())
        .replace("{count}", &rest.len().to_string()),
    }
}

/// The chip that rides the pointer while a song is being dragged.
pub fn drag_ghost(ctx: &egui::Context, palette: &Palette, locale: Locale) {
    // A song and a sidebar row ride the pointer the same way.
    let chip = egui::DragAndDrop::payload::<DragTrack>(ctx)
        .map(|track| (drag_label(locale, &track), track.image.clone()))
        .or_else(|| {
            egui::DragAndDrop::payload::<DragEntry>(ctx)
                .map(|entry| (entry.title.clone(), entry.image.clone()))
        });
    let Some((title, image)) = chip else {
        return;
    };
    // The payload lives through the release frame; the chip should not.
    if !ctx.input(|input| input.pointer.any_down()) {
        return;
    }
    let Some(pos) = ctx.pointer_latest_pos() else {
        return;
    };
    egui::Area::new(egui::Id::new("drag-ghost"))
        .order(egui::Order::Tooltip)
        .interactable(false)
        .fixed_pos(pos + vec2(16.0, 6.0))
        .show(ctx, |ui| {
            ui.set_opacity(0.9);
            egui::Frame::new()
                .fill(palette.overlay)
                .stroke(Stroke::new(1.0, palette.outline))
                .corner_radius(CornerRadius::same(theme::RADIUS))
                .inner_margin(egui::Margin::symmetric(10, 6))
                .shadow(egui::epaint::Shadow {
                    offset: [0, 4],
                    blur: 16,
                    spread: 0,
                    color: palette.shadow,
                })
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.set_max_width(280.0);
                        ui.spacing_mut().item_spacing.x = 8.0;
                        cover(ui, palette, image.as_deref(), 24.0, 4.0, Icon::Music);
                        ui.add(
                            egui::Label::new(
                                egui::RichText::new(&title)
                                    .font(theme::medium(13.0))
                                    .color(palette.text),
                            )
                            .truncate()
                            .selectable(false),
                        );
                    });
                });
        });
}

/// A warning once Spotify refused a change, with the reason on hover.
/// A change on its way has no mark (its row is dimmed instead), unless
/// `signs` asks for a + or − beside it. Placed before the name, which a
/// narrow column may cut off.
pub fn sync_badge(
    ui: &mut Ui,
    palette: &Palette,
    locale: Locale,
    signs: bool,
    sync: &crate::model::RowSync,
) {
    use crate::model::RowSync;
    let (sign, text) = match sync {
        // Translators: Shown on a song being added to a playlist that Spotify has not confirmed yet.
        RowSync::Waiting => ("+", gettext(locale, "Being added").into_owned()),
        // Translators: Shown on a song being removed from a playlist that Spotify has not confirmed yet.
        RowSync::Removing => ("\u{2212}", gettext(locale, "Being removed").into_owned()),
        RowSync::Failed(_) => ("", String::new()),
    };
    if !sign.is_empty() {
        if !signs {
            return;
        }
        let (rect, response) = ui.allocate_exact_size(vec2(10.0, 14.0), Sense::hover());
        ui.painter().text(
            rect.center(),
            egui::Align2::CENTER_CENTER,
            sign,
            egui::FontId::proportional(15.0),
            palette.secondary,
        );
        response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Label, true, &text));
        response.on_hover_text(text);
        return;
    }
    let (icon, color, text) = match sync {
        RowSync::Waiting | RowSync::Removing => return,
        RowSync::Failed(reason) => (
            Icon::CircleAlert,
            palette.danger,
            // Translators: Shown on a playlist change Spotify refused; {reason} says why.
            gettext(locale, "Not saved to Spotify: {reason}").replace("{reason}", reason),
        ),
    };
    let (rect, response) = ui.allocate_exact_size(vec2(14.0, 14.0), Sense::hover());
    theme::paint_icon(ui, icon, rect, 13.0, color);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Label, true, &text));
    response.on_hover_text(text);
}

pub fn explicit_badge(ui: &mut Ui, palette: &Palette) {
    let (rect, _) = ui.allocate_exact_size(vec2(15.0, 15.0), Sense::hover());
    ui.painter()
        .rect_filled(rect, CornerRadius::same(2), palette.secondary);
    ui.painter().text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        "E",
        theme::bold(9.5),
        palette.window,
    );
}

/// The header row above a track table.
/// The column headings above a track table. Answers with the heading that
/// was clicked, so the table can sort by it.
// The column switches and the language are independent inputs of one
// drawing call; a struct would exist only to carry them here.
#[expect(clippy::fn_params_excessive_bools, clippy::too_many_arguments)]
pub fn table_header(
    ui: &mut Ui,
    palette: &Palette,
    locale: Locale,
    show_album: bool,
    show_added: bool,
    show_added_by: bool,
    show_plays: bool,
    show_cover: bool,
    sort: Option<crate::model::TableSort>,
) -> Option<crate::model::SortColumn> {
    use crate::model::SortColumn;
    let width = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(vec2(width, 34.0), Sense::hover());
    let font = theme::regular(12.0);
    let color = palette.secondary;
    let mut clicked = None;
    let mut heading = |ui: &mut Ui, x: f32, text: &str, column: SortColumn| {
        let active = sort.filter(|sort| sort.column == column);
        let galley =
            ui.painter()
                .layout_no_wrap(text.to_string(), font.clone(), egui::Color32::PLACEHOLDER);
        let size = galley.size();
        let arrow_room = if active.is_some() { 13.0 } else { 0.0 };
        let top_left = pos2(x, rect.center().y - size.y / 2.0);
        let head =
            Rect::from_min_size(top_left, size + vec2(arrow_room, 0.0)).expand2(vec2(4.0, 8.0));
        let response = ui.interact(head, ui.id().with(("table-header", text)), Sense::click());
        response.widget_info(|| {
            egui::WidgetInfo::labeled(
                egui::WidgetType::Button,
                ui.is_enabled(),
                gettext(
                    locale,
                    // Translators: {column} is a column heading of a song list, such as Title.
                    "Sort by {column}",
                )
                .replace("{column}", text),
            )
        });
        theme::focus_ring(ui, &response);
        let color = if active.is_some() {
            palette.accent
        } else if response.hovered() {
            palette.text
        } else {
            color
        };
        ui.painter().galley(top_left, galley, color);
        if let Some(sort) = active {
            // Drawn, not typed: an arrow glyph relies on the loaded fonts
            // and rendered as a hollow box on some machines.
            let center = pos2(top_left.x + size.x + 8.0, rect.center().y);
            let (wing, tip) = if sort.ascending {
                (2.8, -3.2)
            } else {
                (-2.8, 3.2)
            };
            ui.painter().add(egui::Shape::convex_polygon(
                vec![
                    center + vec2(-4.0, wing),
                    center + vec2(4.0, wing),
                    center + vec2(0.0, tip),
                ],
                color,
                egui::Stroke::NONE,
            ));
        }
        if response.clicked() {
            clicked = Some(column);
        }
    };
    let mut number_clicked = false;
    let mut x = rect.left() + 8.0;
    {
        let number = Rect::from_center_size(pos2(x + 22.0, rect.center().y), vec2(30.0, 22.0));
        // With no sort chosen the list already plays its own order, and
        // the # says so: lit, arrow pointing down the list.
        let natural = sort.is_none();
        let active = sort.filter(|sort| sort.column == SortColumn::Index);
        let response = ui.interact(number, ui.id().with("table-header-number"), Sense::click());
        response.widget_info(|| {
            egui::WidgetInfo::labeled(
                egui::WidgetType::Button,
                ui.is_enabled(),
                gettext(locale, "Sort by playlist order"),
            )
        });
        theme::focus_ring(ui, &response);
        let number_color = if natural || active.is_some() {
            palette.accent
        } else if response.hovered() {
            palette.text
        } else {
            color
        };
        ui.painter().text(
            number.center(),
            egui::Align2::CENTER_CENTER,
            "#",
            font.clone(),
            number_color,
        );
        if let Some(ascending) = active
            .map(|sort| sort.ascending)
            .or(natural.then_some(true))
        {
            let center = pos2(number.center().x + 12.0, rect.center().y);
            let (wing, tip) = if ascending { (2.8, -3.2) } else { (-2.8, 3.2) };
            ui.painter().add(egui::Shape::convex_polygon(
                vec![
                    center + vec2(-4.0, wing),
                    center + vec2(4.0, wing),
                    center + vec2(0.0, tip),
                ],
                number_color,
                egui::Stroke::NONE,
            ));
        }
        if response
            .on_hover_text(gettext(locale, "Original order, reversed"))
            .clicked()
        {
            number_clicked = true;
        }
    }
    x += 44.0;
    if show_cover {
        x += 52.0;
    }
    heading(
        ui,
        x,
        &pgettext(locale, "column heading", "TITLE"),
        SortColumn::Title,
    );
    let medium = width > 560.0;
    let wide = width > 760.0;
    let album_width = if show_album && medium {
        (width * 0.28).clamp(140.0, 360.0)
    } else {
        0.0
    };
    let added_width = if show_added && wide { 120.0 } else { 0.0 };
    let extra_wide = width > 920.0;
    let added_by_width = if show_added_by && extra_wide {
        130.0
    } else {
        0.0
    };
    let plays_width = if show_plays && plays_fit(width) {
        PLAYS_WIDTH
    } else {
        0.0
    };
    let right_fixed = 36.0 + 56.0 + 36.0 + 8.0;
    let mut cx =
        rect.right() - right_fixed - plays_width - added_width - added_by_width - album_width;
    if album_width > 0.0 {
        heading(
            ui,
            cx,
            &pgettext(locale, "column heading", "ALBUM"),
            SortColumn::Album,
        );
        cx += album_width;
    }
    if added_by_width > 0.0 {
        heading(
            ui,
            cx,
            &pgettext(locale, "column heading", "ADDED BY"),
            SortColumn::AddedBy,
        );
        cx += added_by_width;
    }
    if added_width > 0.0 {
        heading(
            ui,
            cx,
            &pgettext(locale, "column heading", "DATE ADDED"),
            SortColumn::Added,
        );
        cx += added_width;
    }
    if plays_width > 0.0 {
        heading(
            ui,
            cx,
            &pgettext(locale, "column heading", "PLAYS"),
            SortColumn::Plays,
        );
    }
    if number_clicked {
        clicked = Some(SortColumn::Index);
    }
    let clock = Rect::from_center_size(
        pos2(rect.right() - 36.0 - 56.0 / 2.0 - 6.0, rect.center().y),
        Vec2::splat(15.0),
    );
    let duration_active = sort.is_some_and(|sort| sort.column == SortColumn::Duration);
    let response = ui.interact(
        clock.expand(8.0),
        ui.id().with("table-header-duration"),
        Sense::click(),
    );
    response.widget_info(|| {
        egui::WidgetInfo::labeled(
            egui::WidgetType::Button,
            ui.is_enabled(),
            gettext(locale, "Sort by duration"),
        )
    });
    theme::focus_ring(ui, &response);
    let clock_color = if duration_active {
        palette.accent
    } else if response.hovered() {
        palette.text
    } else {
        color
    };
    Icon::Clock.image(clock_color, 15.0).paint_at(ui, clock);
    if let Some(sort) = sort.filter(|sort| sort.column == SortColumn::Duration) {
        let center = pos2(clock.right() + 9.0, rect.center().y);
        let (wing, tip) = if sort.ascending {
            (2.8, -3.2)
        } else {
            (-2.8, 3.2)
        };
        ui.painter().add(egui::Shape::convex_polygon(
            vec![
                center + vec2(-4.0, wing),
                center + vec2(4.0, wing),
                center + vec2(0.0, tip),
            ],
            clock_color,
            egui::Stroke::NONE,
        ));
    }
    if response
        .on_hover_text(gettext(locale, "Sort by duration"))
        .clicked()
    {
        clicked = Some(SortColumn::Duration);
    }
    ui.painter().hline(
        rect.x_range().shrink(8.0),
        rect.bottom() - 0.5,
        Stroke::new(1.0, palette.outline),
    );
    ui.add_space(6.0);
    clicked
}

/// Lays out text limited to `max_rows` lines, ending with an ellipsis.
pub fn ellipsized(
    ui: &Ui,
    text: &str,
    font: egui::FontId,
    color: Color32,
    width: f32,
    max_rows: usize,
) -> std::sync::Arc<egui::Galley> {
    crate::bidi::layout(
        ui.painter(),
        text,
        font,
        color,
        width,
        max_rows,
        Some(crate::bidi::ELLIPSIS),
    )
}

pub struct CardResponse {
    /// Give attached menus an item-based ID: hovering a Play button can shift
    /// later cards' automatic response IDs.
    pub response: egui::Response,
    pub clicked: bool,
    pub play: bool,
}

/// The cover a [`card`] shows: its shape and what its play control does.
#[derive(Clone, Copy, Default)]
pub struct CardCover {
    /// A circular cover, as an artist's portrait.
    pub circular: bool,
    /// Hover offers a play control; cards that only navigate leave it off.
    pub playable: bool,
    /// The card's context is the one playing, so the control pauses.
    pub playing: bool,
}

impl CardCover {
    /// A square cover that plays on hover.
    pub fn square(playing: bool) -> Self {
        Self {
            playable: true,
            playing,
            ..Self::default()
        }
    }

    /// A circular artist portrait that plays on hover.
    pub fn portrait(playing: bool) -> Self {
        Self {
            circular: true,
            ..Self::square(playing)
        }
    }
}

/// Fixed height of a [`card`] row for virtualised grids.
pub fn card_row_height(ui: &mut Ui) -> f32 {
    const PAD: f32 = 12.0;
    const TITLE_GAP: f32 = 10.0;
    const SUBTITLE_GAP: f32 = 2.0;
    const BOTTOM_PAD: f32 = 8.0;
    let image_size = CARD_ART;
    let title_font = theme::semibold(14.0);
    let subtitle_font = theme::regular(12.5);
    let (title_row, subtitle_row) = ui.fonts_mut(|fonts| {
        (
            fonts.row_height(&title_font),
            fonts.row_height(&subtitle_font),
        )
    });
    PAD + image_size + TITLE_GAP + title_row + SUBTITLE_GAP + 2.0 * subtitle_row + BOTTOM_PAD
}

/// A cover-and-title card for grids and shelves.
pub fn card(
    ui: &mut Ui,
    app: &mut App,
    image: Option<&str>,
    title: &str,
    subtitle: &str,
    cover: CardCover,
) -> CardResponse {
    let CardCover {
        circular,
        playable,
        playing,
    } = cover;
    let palette = app.palette;
    const PAD: f32 = 12.0;
    const TITLE_GAP: f32 = 10.0;
    const SUBTITLE_GAP: f32 = 2.0;
    const BOTTOM_PAD: f32 = 8.0;
    let image_size = CARD_ART;
    let text_width = image_size;
    let title_font = theme::semibold(14.0);
    let subtitle_font = theme::regular(12.5);
    // Every card reserves the title row and two subtitle rows, whatever its
    // own subtitle needs: a two-line subtitle then sits inside the hover
    // background, and a shelf that mixes one- and two-line subtitles keeps
    // its covers on one line instead of centring cards of different heights.
    let (title_row, subtitle_row) = ui.fonts_mut(|fonts| {
        (
            fonts.row_height(&title_font),
            fonts.row_height(&subtitle_font),
        )
    });
    let height =
        PAD + image_size + TITLE_GAP + title_row + SUBTITLE_GAP + 2.0 * subtitle_row + BOTTOM_PAD;
    let (rect, response) = ui.allocate_exact_size(vec2(CARD_WIDTH, height), Sense::click());
    response.widget_info(|| {
        egui::WidgetInfo::labeled(
            egui::WidgetType::Button,
            ui.is_enabled(),
            format!("{title}, {subtitle}"),
        )
    });
    if response.gained_focus() {
        response.scroll_to_me(None);
    }
    let mut play = false;
    if ui.is_rect_visible(rect) {
        let hovered = ui.rect_contains_pointer(rect);
        if hovered {
            ui.painter().rect_filled(
                rect,
                CornerRadius::same(theme::RADIUS),
                palette
                    .surface_hover
                    .gamma_multiply(if palette.dark { 0.8 } else { 1.0 }),
            );
        }
        let image_rect = Rect::from_min_size(rect.min + vec2(PAD, PAD), Vec2::splat(image_size));
        let radius = if circular { image_size / 2.0 } else { 6.0 };
        paint_shadow(ui, &palette, image_rect, radius);
        paint_cover(
            ui,
            &palette,
            image,
            image_rect,
            radius,
            if circular { Icon::User } else { Icon::Music },
            Some(app.backend.art()),
        );
        let text_left = rect.left() + PAD;
        let title_galley = ellipsized(ui, title, title_font, palette.text, text_width, 1);
        let title_rect = Rect::from_min_size(
            pos2(text_left, image_rect.bottom() + TITLE_GAP),
            vec2(text_width, title_row),
        );
        let title_pos = match title_galley.job.halign {
            Align::RIGHT => pos2(title_rect.right(), title_rect.top()),
            Align::Center => pos2(title_rect.center().x, title_rect.top()),
            _ => title_rect.min,
        };
        ui.painter().galley(title_pos, title_galley, palette.text);
        let subtitle_galley = ellipsized(
            ui,
            subtitle,
            subtitle_font,
            palette.secondary,
            text_width,
            2,
        );
        let subtitle_rect = Rect::from_min_size(
            pos2(text_left, title_rect.bottom() + SUBTITLE_GAP),
            vec2(text_width, 2.0 * subtitle_row),
        );
        let subtitle_pos = match subtitle_galley.job.halign {
            Align::RIGHT => pos2(subtitle_rect.right(), subtitle_rect.top()),
            Align::Center => pos2(subtitle_rect.center().x, subtitle_rect.top()),
            _ => subtitle_rect.min,
        };
        ui.painter()
            .galley(subtitle_pos, subtitle_galley, palette.secondary);

        if playable && (hovered || touch_screen()) {
            let button_rect = Rect::from_center_size(
                pos2(image_rect.right() - 26.0, image_rect.bottom() - 26.0),
                Vec2::splat(44.0),
            );
            let mut child = ui.new_child(
                UiBuilder::new()
                    .max_rect(button_rect)
                    .layout(Layout::centered_and_justified(egui::Direction::LeftToRight)),
            );
            play = theme::circle_button(
                &mut child,
                if playing {
                    Icon::PauseFilled
                } else {
                    Icon::PlayFilled
                },
                44.0,
                palette.accent,
                palette.accent_hover,
                palette.on_accent,
                &gettext(app.locale, if playing { "Pause" } else { "Play" }),
            )
            .clicked();
        }
    }
    crate::autoscroll::row(ui, &response);
    theme::focus_ring(ui, &response);
    CardResponse {
        clicked: response.clicked() && !play,
        response,
        play,
    }
}

/// A horizontal shelf of cards with a title.
pub fn shelf(
    ui: &mut Ui,
    palette: &Palette,
    id: &str,
    title: &str,
    add_contents: impl FnOnce(&mut Ui),
) {
    ui.add_space(8.0);
    theme::section_title(ui, palette, title);
    shelf_cards(ui, id, add_contents);
}

/// A shelf whose title opens a page, as Your top songs does; true when the
/// title was clicked.
pub fn linked_shelf(
    ui: &mut Ui,
    palette: &Palette,
    id: &str,
    title: &str,
    add_contents: impl FnOnce(&mut Ui),
) -> bool {
    ui.add_space(8.0);
    let clicked = theme::link(ui, title, theme::bold(17.0), palette.text).clicked();
    shelf_cards(ui, id, add_contents);
    clicked
}

fn shelf_cards(ui: &mut Ui, id: &str, add_contents: impl FnOnce(&mut Ui)) {
    ui.add_space(4.0);
    let shelf = ui.scope(|ui| {
        crate::autoscroll::show(
            ui,
            egui::ScrollArea::horizontal().id_salt(id),
            egui::Vec2b::new(true, false),
            |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = CARD_GAP / 2.0;
                    add_contents(ui);
                });
            },
        );
    });
    // A sideways drag on the shelf scrolls it, not the phone's panes.
    crate::ui::phone::panes::keeps_sideways(ui.ctx(), shelf.response.rect);
    ui.add_space(12.0);
}

/// A wrapping grid of cards.
pub fn grid(ui: &mut Ui, add_contents: impl FnOnce(&mut Ui)) {
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(CARD_GAP / 2.0, CARD_GAP);
        add_contents(ui);
    });
}

/// The colour of a skeleton's shapes: the surface a loaded row or card
/// draws on, so the page keeps its look while it loads.
fn skeleton_fill(palette: &Palette) -> egui::Color32 {
    palette
        .surface_hover
        .gamma_multiply(if palette.dark { 0.9 } else { 1.0 })
}

/// How wide a skeleton's text bar is, as a share of its room: varied by
/// row so the placeholder reads as a list rather than a grid.
fn skeleton_share(index: usize, line: usize) -> f32 {
    const SHARES: [f32; 5] = [0.62, 0.48, 0.71, 0.55, 0.4];
    SHARES[(index * 2 + line) % SHARES.len()] * if line == 0 { 1.0 } else { 0.7 }
}

/// Placeholder rows shaped like the songs a page is loading, in place of a
/// spinner (#674): a cover and two lines each. They are drawn once and do
/// not move, so loading asks for no frames. Screen readers hear Loading….
pub fn skeleton_rows(ui: &mut Ui, palette: &Palette, locale: Locale, count: usize) {
    let fill = skeleton_fill(palette);
    let (rect, response) = ui.allocate_exact_size(
        vec2(ui.available_width(), theme::ROW_HEIGHT * count as f32),
        Sense::hover(),
    );
    response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::WidgetType::Label, true, gettext(locale, "Loading…"))
    });
    if !ui.is_rect_visible(rect) {
        return;
    }
    let painter = ui.painter_at(rect);
    for index in 0..count {
        let top = rect.top() + theme::ROW_HEIGHT * index as f32;
        let cover = Rect::from_min_size(
            pos2(rect.left() + 12.0, top + (theme::ROW_HEIGHT - 40.0) / 2.0),
            Vec2::splat(40.0),
        );
        painter.rect_filled(cover, CornerRadius::same(4), fill);
        let room = (rect.right() - cover.right() - 32.0).clamp(0.0, 420.0);
        for (line, (y, height)) in [(top + 18.0, 10.0), (top + 34.0, 8.0)]
            .into_iter()
            .enumerate()
        {
            let bar = Rect::from_min_size(
                pos2(cover.right() + 14.0, y),
                vec2(room * skeleton_share(index, line), height),
            );
            painter.rect_filled(bar, CornerRadius::same(4), fill);
        }
    }
}

/// Placeholder cards for a shelf that is loading, the size of the cards it
/// will show, round for artists. Like [`skeleton_rows`], they do not move.
pub fn skeleton_cards(ui: &mut Ui, palette: &Palette, locale: Locale, count: usize, round: bool) {
    const PAD: f32 = 12.0;
    let height = PAD + CARD_ART + 10.0 + 14.0 + 6.0 + 10.0 + PAD;
    skeleton_cards_sized(ui, palette, locale, count, round, height);
}

/// Fills a previous card grid's height with placeholders. Each row uses at
/// least the loaded card height, including its two subtitle lines, and shares
/// any extra room (such as the old Load more button) across the rows.
pub fn skeleton_cards_filling(
    ui: &mut Ui,
    palette: &Palette,
    locale: Locale,
    count: usize,
    round: bool,
    min_height: f32,
) {
    let spacing = CARD_GAP / 2.0;
    let columns = ((ui.available_width() + spacing) / (CARD_WIDTH + spacing))
        .floor()
        .max(1.0) as usize;
    let rows = count.max(1).div_ceil(columns);
    let height = ((min_height - CARD_GAP * rows.saturating_sub(1) as f32) / rows as f32)
        .max(card_row_height(ui));
    skeleton_cards_sized(ui, palette, locale, count, round, height);
}

/// Draws skeleton covers and text at an explicitly chosen row height.
fn skeleton_cards_sized(
    ui: &mut Ui,
    palette: &Palette,
    locale: Locale,
    count: usize,
    round: bool,
    height: f32,
) {
    let fill = skeleton_fill(palette);
    const PAD: f32 = 12.0;
    for index in 0..count {
        let (rect, response) = ui.allocate_exact_size(vec2(CARD_WIDTH, height), Sense::hover());
        if index == 0 {
            response.widget_info(|| {
                egui::WidgetInfo::labeled(
                    egui::WidgetType::Label,
                    true,
                    gettext(locale, "Loading…"),
                )
            });
        }
        if !ui.is_rect_visible(rect) {
            continue;
        }
        let painter = ui.painter();
        let art = Rect::from_min_size(rect.min + vec2(PAD, PAD), Vec2::splat(CARD_ART));
        let radius = if round { CARD_ART / 2.0 } else { 6.0 };
        painter.rect_filled(art, CornerRadius::same(radius as u8), fill);
        let title = Rect::from_min_size(
            pos2(art.left(), art.bottom() + 12.0),
            vec2(CARD_ART * skeleton_share(index, 0), 12.0),
        );
        painter.rect_filled(title, CornerRadius::same(4), fill);
        let subtitle = Rect::from_min_size(
            pos2(art.left(), title.bottom() + 8.0),
            vec2(CARD_ART * skeleton_share(index, 1), 9.0),
        );
        painter.rect_filled(subtitle, CornerRadius::same(4), fill);
    }
}

/// Its spinner's frames are noted as asked for by the caller, so the
/// `frame-rate` readout names which list is still loading.
#[track_caller]
pub fn loading_row(ui: &mut Ui, palette: &Palette, locale: Locale) {
    let row = ui
        .horizontal(|ui| {
            ui.add_space(8.0);
            theme::spinner(ui, 18.0, palette.accent);
            theme::subtle(ui, palette, &gettext(locale, "Loading…"));
        })
        .response;
    // Asked here as well as in the spinner, out of the closure, so the
    // frames are noted as the caller's.
    if ui.is_rect_visible(row.rect) {
        theme::repaint_after(ui.ctx(), theme::spinner_frame(ui));
    }
}

pub fn sanitize_error_message<'a>(message: &'a str, locale: Locale) -> std::borrow::Cow<'a, str> {
    if message.contains("http://")
        || message.contains("https://")
        || message.contains("error sending request for url")
        || message.contains("dns error")
        || message.contains("connection closed")
    {
        gettext(locale, "Network connection error. Check your connection.")
    } else {
        std::borrow::Cow::Borrowed(message)
    }
}

pub fn error_row(ui: &mut Ui, app: &mut App, message: &str, retry: Option<Page>) {
    let palette = app.palette;
    let sanitized = sanitize_error_message(message, app.locale);
    ui.horizontal(|ui| {
        ui.add_space(8.0);
        theme::icon(ui, Icon::CircleAlert, 16.0, palette.danger);
        theme::text(
            ui,
            sanitized.as_ref(),
            theme::regular(13.0),
            palette.secondary,
        );
        if let Some(page) = retry
            && theme::soft_button(
                ui,
                &palette,
                Some(Icon::Refresh),
                &gettext(app.locale, "Retry"),
                false,
            )
            .clicked()
        {
            app.actions.push(Action::Reload(page));
        }
    });
}

pub fn empty_state(ui: &mut Ui, palette: &Palette, icon: Icon, title: &str, body: &str) {
    ui.add_space(48.0);
    ui.vertical_centered(|ui| {
        theme::icon(ui, icon, 40.0, palette.dim);
        ui.add_space(8.0);
        theme::text(ui, title, theme::semibold(16.0), palette.text);
        ui.add_space(2.0);
        theme::text(ui, body, theme::regular(13.5), palette.secondary);
    });
}

pub enum SliderEvent {
    None,
    Dragging(f32),
    Committed(f32),
}

/// Whole notches the wheel turned over `response` since last asked, up
/// being positive. A mouse's detent is one event, however many lines the
/// system multiplies it into (Windows says three by default, #103); a
/// free-spinning wheel's fractional lines and a trackpad's points add up
/// to the same steps, fifty points to a notch.
pub fn wheel_notches(ui: &Ui, response: &egui::Response) -> i32 {
    const NOTCH: f32 = 50.0;
    if !response.hovered() {
        return 0;
    }
    let (lines, points) = ui.input(|input| {
        let mut lines = 0.0f32;
        let mut points = 0.0f32;
        for event in &input.events {
            if let egui::Event::MouseWheel { unit, delta, .. } = event {
                match unit {
                    egui::MouseWheelUnit::Line | egui::MouseWheelUnit::Page => {
                        lines += if delta.y.abs() >= 1.0 {
                            delta.y.signum()
                        } else {
                            delta.y
                        };
                    }
                    egui::MouseWheelUnit::Point => points += delta.y,
                }
            }
        }
        (lines, points)
    });
    let id = response.id.with("wheel");
    let total = ui.data(|data| data.get_temp::<f32>(id)).unwrap_or(0.0) + points + lines * NOTCH;
    let notches = (total / NOTCH).trunc();
    ui.data_mut(|data| data.insert_temp(id, total - notches * NOTCH));
    notches as i32
}

/// How a list row (track, library row or card) senses the pointer. Rows
/// can be dragged onto playlists, but on a touch screen a finger drag must
/// scroll the list instead, so Android rows sense clicks only.
pub fn row_sense() -> Sense {
    if cfg!(target_os = "android") {
        Sense::click()
    } else {
        Sense::click_and_drag()
    }
}

/// A thin horizontal slider whose handle appears on hover, for seeking and
/// volume. `value` is 0..=1.
pub fn thin_slider(
    ui: &mut Ui,
    palette: &Palette,
    id: egui::Id,
    label: &str,
    value: f32,
    width: f32,
    wheel_step: Option<f32>,
) -> SliderEvent {
    thin_slider_in(ui, palette, id, label, value, width, wheel_step, None).0
}

/// [`thin_slider`], taking the pointer over `hit` when given, a room
/// around the drawn bar, so a press near it still lands. Gives where along
/// the bar the pointer rests, 0..=1, while it hovers without pressing.
#[allow(clippy::too_many_arguments)]
pub fn thin_slider_in(
    ui: &mut Ui,
    palette: &Palette,
    id: egui::Id,
    label: &str,
    value: f32,
    width: f32,
    wheel_step: Option<f32>,
    hit: Option<Rect>,
) -> (SliderEvent, Option<f32>) {
    let (_, rect) = ui.allocate_space(vec2(width, 16.0));
    let (event, shown, active, hover) =
        slider_input(ui, id, label, value, rect, hit, wheel_step);
    if ui.is_rect_visible(rect) {
        let bar = Rect::from_center_size(rect.center(), vec2(rect.width(), 4.0));
        let track_color = if palette.dark {
            Color32::from_white_alpha(50)
        } else {
            Color32::from_black_alpha(40)
        };
        ui.painter().rect_filled(bar, 2.0, track_color);
        let filled = Rect::from_min_max(
            bar.min,
            pos2(bar.left() + bar.width() * shown.clamp(0.0, 1.0), bar.max.y),
        );
        let fill = if active { palette.accent } else { palette.text };
        ui.painter().rect_filled(filled, 2.0, fill);
        if active {
            ui.painter()
                .circle_filled(pos2(filled.right(), bar.center().y), 6.0, palette.text);
        }
    }
    (event, hover)
}

/// The volume as a triangle rising to the right, `size` across and up,
/// filled to `value` (0..=1) in the accent. A click sets the volume where
/// it lands; a drag moves it from where it was, by as far as the pointer
/// goes. With `snap` both settle on tens of percent, and a drag only moves
/// once the pointer reaches the next ten; Shift gives any percent. The
/// wheel, keys and screen readers work as on [`thin_slider`].
#[allow(clippy::too_many_arguments)]
pub fn volume_triangle(
    ui: &mut Ui,
    palette: &Palette,
    id: egui::Id,
    label: &str,
    value: f32,
    size: Vec2,
    wheel_step: Option<f32>,
    snap: bool,
) -> SliderEvent {
    let (_, rect) = ui.allocate_space(size);
    let response = ui.interact(rect, id, Sense::click_and_drag());
    let dragging_value = ui.data(|data| data.get_temp::<f32>(id));
    let start_id = id.with("from");
    let mut event = SliderEvent::None;
    if response.drag_started() {
        let origin = ui
            .input(|input| input.pointer.press_origin())
            .or(response.interact_pointer_pos())
            .map_or(rect.left(), |pos| pos.x);
        ui.data_mut(|data| data.insert_temp(start_id, (value, origin)));
    }
    if response.dragged()
        && let Some((from, origin)) = ui.data(|data| data.get_temp::<(f32, f32)>(start_id))
        && let Some(pos) = response.interact_pointer_pos()
    {
        let fine = !snap || ui.input(|input| input.modifiers.shift);
        let v = triangle_value(from, (pos.x - origin) / rect.width().max(1.0), fine);
        ui.data_mut(|data| data.insert_temp(id, v));
        event = SliderEvent::Dragging(v);
    }
    if response.drag_stopped() {
        let v = dragging_value.unwrap_or(value);
        ui.data_mut(|data| {
            data.remove::<f32>(id);
            data.remove::<(f32, f32)>(start_id);
        });
        event = SliderEvent::Committed(v);
    } else if response.clicked()
        && let Some(pos) = response.interact_pointer_pos()
    {
        let fine = !snap || ui.input(|input| input.modifiers.shift);
        let at = ((pos.x - rect.left()) / rect.width().max(1.0)).clamp(0.0, 1.0);
        let v = if fine {
            (at * 100.0).round() / 100.0
        } else {
            (at * 10.0).round() / 10.0
        };
        event = SliderEvent::Committed(v);
    }
    let (event, shown, active) = slider_keys(
        ui,
        &response,
        label,
        value,
        wheel_step,
        event,
        dragging_value,
    );
    if ui.is_rect_visible(rect) {
        let painter = ui.painter_at(rect.expand(2.0));
        let wedge = |fraction: f32| {
            vec![
                rect.left_bottom(),
                pos2(rect.left() + rect.width() * fraction, rect.bottom()),
                pos2(
                    rect.left() + rect.width() * fraction,
                    rect.bottom() - rect.height() * fraction,
                ),
            ]
        };
        let track = if palette.dark {
            Color32::from_white_alpha(40)
        } else {
            Color32::from_black_alpha(30)
        };
        painter.add(egui::Shape::convex_polygon(
            wedge(1.0),
            track,
            egui::Stroke::NONE,
        ));
        let shown = shown.clamp(0.0, 1.0);
        if shown > 0.0 {
            painter.add(egui::Shape::convex_polygon(
                wedge(shown),
                palette.accent,
                egui::Stroke::NONE,
            ));
        }
        if active {
            let x = rect.left() + rect.width() * shown;
            let top = rect.bottom() - (rect.height() * shown).max(6.0);
            painter.rect_filled(
                Rect::from_min_max(pos2(x - 1.0, top), pos2(x + 1.0, rect.bottom())),
                1.0,
                palette.text,
            );
        }
    }
    event
}

/// Where a drag `moved` (in the triangle's widths) takes the volume from
/// `from`: the next ten percent in that direction once the pointer reaches
/// it, so a small move doesn't jump the other way, or any percent when
/// `fine`.
fn triangle_value(from: f32, moved: f32, fine: bool) -> f32 {
    let raw = (from + moved).clamp(0.0, 1.0);
    if fine {
        return (raw * 100.0).round() / 100.0;
    }
    let tens = raw * 10.0;
    let snapped = if moved >= 0.0 {
        (tens + 1e-4).floor() / 10.0
    } else {
        (tens - 1e-4).ceil() / 10.0
    };
    if moved >= 0.0 {
        snapped.max(from)
    } else {
        snapped.min(from)
    }
    .clamp(0.0, 1.0)
}

/// How far either side of the playhead a moving seek bar follows the sound.
const STRIP_REACH: f32 = 96.0;
/// How much of the motion stays while the pointer is on the seek bar, so
/// where it points reads steadily.
const STRIP_CALM: f32 = 0.35;

/// A seek-bar bar's height, from 0 to 1, with the sound moving it: the
/// song's own `section` height far from the playhead, and near it, `near`
/// from 0 to 1, the band's `level`, calmer while `active`.
pub(crate) fn strip_height(section: f32, level: f32, near: f32, active: bool) -> f32 {
    let motion = near * if active { STRIP_CALM } else { 1.0 };
    let live = 0.12 + 0.88 * level.clamp(0.0, 1.0);
    (section * (1.0 - motion) + live * motion).clamp(0.0, 1.0)
}

/// The seek bar drawn as the song's waveform, `height` points tall:
/// mirrored rounded bars, tall where the song is loud and short where it is
/// quiet, each section evened out ([`crate::waveform::Wave::sections`]).
/// Their colour runs across `colours` from the song's darkest sound to its
/// brightest, dimmer where it is darker, so its sections read apart in the
/// same colours as the visualizers; with no colours, it runs the rainbow
/// from red for bass to blue for treble. What has played is drawn whole,
/// what comes faint, and what has not been heard yet as the thin bar's
/// track. The playhead always shows. It takes the pointer, keys and screen
/// readers as [`thin_slider_in`] does, over `hit` when given, and gives
/// where along it the pointer rests as that does.
/// With `live`, the sound playing now, the bars near the playhead follow
/// it, for a seek bar that moves in place of the visualizer. Each bar,
/// once settled, holds still for the rest of `play` ([`App::wave_play`]).
///
/// [`App::wave_play`]: crate::app::App::wave_play
#[allow(clippy::too_many_arguments)]
pub fn wave_slider(
    ui: &mut Ui,
    palette: &Palette,
    id: egui::Id,
    label: &str,
    value: f32,
    width: f32,
    height: f32,
    wave: &crate::waveform::Wave,
    play: u64,
    accent: Option<Color32>,
    live: Option<&[f32]>,
    hit: Option<Rect>,
) -> (SliderEvent, Option<f32>) {
    let (_, rect) = ui.allocate_space(vec2(width, height));
    let (event, shown, active, hover) = slider_input(ui, id, label, value, rect, hit, None);
    if !ui.is_rect_visible(rect) {
        return (event, hover);
    }
    // Finer bars on a short bar, where wide ones would read as blocks.
    let pitch = if height >= 40.0 { 4.0 } else { 3.0 };
    let bar = pitch - 1.4;
    let painter = ui.painter_at(rect.expand(2.0));
    let count = ((rect.width() / pitch).floor() as usize).max(1);
    let middle = rect.center().y;
    let half = rect.height() / 2.0 - 1.0;
    // The thin bar's track, so what is not heard yet reads as the bar.
    let unheard = if palette.dark {
        Color32::from_white_alpha(50)
    } else {
        Color32::from_black_alpha(40)
    };
    let track = |from: f32, to: f32| {
        painter.rect_filled(
            Rect::from_min_max(pos2(from, middle - 1.0), pos2(to, middle + 1.0)),
            1.0,
            unheard,
        );
    };
    let played_x = rect.left() + rect.width() * shown.clamp(0.0, 1.0);
    let mut unheard_from = None;
    // A bar once settled keeps its height and colour while the rest of the
    // song is heard (round 181), for this play of it: the same song again
    // settles afresh, on all that was heard of it before.
    let held_id = id.with("held-sections");
    type Held = (String, u64, Vec<Option<crate::waveform::Section>>);
    let (mut held_uri, mut held_play, mut held) = ui
        .data(|data| data.get_temp::<Held>(held_id))
        .unwrap_or_default();
    if held_uri != wave.uri || held_play != play {
        held_uri.clone_from(&wave.uri);
        held_play = play;
        held.clear();
    }
    let sections = wave.held_sections(count, &mut held);
    ui.data_mut(|data| data.insert_temp::<Held>(held_id, (held_uri, held_play, held)));
    for (index, section) in sections.into_iter().enumerate() {
        let x = rect.left() + index as f32 * pitch;
        let Some(section) = section else {
            unheard_from.get_or_insert(x);
            continue;
        };
        if let Some(start) = unheard_from.take() {
            track(start, x - 1.0);
        }
        let color = super::player_bar::wave_colour(accent, palette.dark, section.tone);
        let played = x + pitch * 0.5 <= played_x;
        let alpha = match (played, active) {
            (true, _) => 1.0,
            (false, true) => 0.45,
            (false, false) => 0.3,
        };
        let height = match live.filter(|live| !live.is_empty()) {
            // Near the playhead, the bars follow the sound playing now: the
            // bass at the playhead, the treble further out on both sides.
            Some(live) => {
                let distance = ((x + bar / 2.0 - played_x) / STRIP_REACH).abs();
                if distance < 1.0 {
                    let near = (1.0 - distance * distance).powi(2);
                    let band = ((distance * live.len() as f32) as usize).min(live.len() - 1);
                    strip_height(section.height, live[band], near, active)
                } else {
                    section.height
                }
            }
            None => section.height,
        };
        let tall = (half * 2.0 * height).max(bar);
        painter.rect_filled(
            Rect::from_center_size(pos2(x + bar / 2.0, middle), vec2(bar, tall)),
            bar / 2.0,
            color.gamma_multiply(alpha),
        );
    }
    if let Some(start) = unheard_from {
        track(start, rect.right());
    }
    painter.rect_filled(
        Rect::from_center_size(
            pos2(played_x, middle),
            vec2(if active { 2.5 } else { 2.0 }, rect.height() + 2.0),
        ),
        1.0,
        palette.text,
    );
    (event, hover)
}

/// What a slider's pointer, keys and screen-reader actions did over `rect`
/// this frame, the value to show, whether it is being handled, and where
/// along it the pointer rests while it hovers without pressing. The pointer
/// is taken over `hit` when given, a room around `rect` that a press near
/// the slider still lands in; the value still runs along `rect`.
fn slider_input(
    ui: &mut Ui,
    id: egui::Id,
    label: &str,
    value: f32,
    rect: Rect,
    hit: Option<Rect>,
    wheel_step: Option<f32>,
) -> (SliderEvent, f32, bool, Option<f32>) {
    let response = ui.interact(hit.unwrap_or(rect), id, Sense::click_and_drag());
    let dragging_value = ui.data(|data| data.get_temp::<f32>(id));
    let along = |pos: egui::Pos2| ((pos.x - rect.left()) / rect.width()).clamp(0.0, 1.0);
    let hover = (response.hovered()
        && !response.is_pointer_button_down_on()
        && !response.dragged()
        && dragging_value.is_none())
    .then(|| response.hover_pos())
    .flatten()
    .map(along);
    let pointer_value = response.interact_pointer_pos().map(along);
    let mut event = SliderEvent::None;
    // Preview on press, before egui's click-or-drag movement threshold.
    if (response.is_pointer_button_down_on() || response.drag_started() || response.dragged())
        && let Some(v) = pointer_value
    {
        ui.data_mut(|data| data.insert_temp(id, v));
        event = SliderEvent::Dragging(v);
    }
    if response.drag_stopped() {
        let v = dragging_value.or(pointer_value).unwrap_or(value);
        ui.data_mut(|data| data.remove::<f32>(id));
        event = SliderEvent::Committed(v);
    } else if response.clicked()
        && let Some(v) = pointer_value
    {
        ui.data_mut(|data| data.remove::<f32>(id));
        event = SliderEvent::Committed(v);
    }
    let (event, shown, active) = slider_keys(
        ui,
        &response,
        label,
        value,
        wheel_step,
        event,
        dragging_value,
    );
    (event, shown, active, hover)
}

/// What a slider takes besides the pointer, for [`slider_input`] and
/// [`volume_triangle`]: the wheel, arrow keys and screen readers' requests,
/// over `event`, the pointer's. Gives the event, the value to show and
/// whether to draw the slider active.
fn slider_keys(
    ui: &mut Ui,
    response: &egui::Response,
    label: &str,
    value: f32,
    wheel_step: Option<f32>,
    mut event: SliderEvent,
    dragging_value: Option<f32>,
) -> (SliderEvent, f32, bool) {
    if let Some(step) = wheel_step
        && response.enabled()
    {
        let notches = wheel_notches(ui, response);
        if notches != 0 {
            event = SliderEvent::Committed((value + step * notches as f32).clamp(0.0, 1.0));
        }
    }
    let step = wheel_step.unwrap_or(0.01);
    let focused = response.has_focus();
    if focused {
        ui.memory_mut(|memory| {
            memory.set_focus_lock_filter(
                response.id,
                egui::EventFilter {
                    horizontal_arrows: true,
                    ..Default::default()
                },
            )
        });
    }
    if response.enabled() {
        ui.input(|input| {
            use egui::accesskit::{Action, ActionData};
            let mut change = input.num_accesskit_action_requests(response.id, Action::Increment)
                as i32
                - input.num_accesskit_action_requests(response.id, Action::Decrement) as i32;
            if focused {
                change += input.num_presses(egui::Key::ArrowRight) as i32
                    - input.num_presses(egui::Key::ArrowLeft) as i32;
            }
            if change != 0 {
                event = SliderEvent::Committed((value + change as f32 * step).clamp(0.0, 1.0));
            }
            for request in input.accesskit_action_requests(response.id, Action::SetValue) {
                if let Some(ActionData::NumericValue(value)) = request.data
                    && value.is_finite()
                {
                    event = SliderEvent::Committed((value / 100.0).clamp(0.0, 1.0) as f32);
                }
            }
        });
    }
    let shown = match &event {
        SliderEvent::Dragging(v) => *v,
        SliderEvent::Committed(v) => *v,
        SliderEvent::None => dragging_value.unwrap_or(value),
    };
    response
        .widget_info(|| egui::WidgetInfo::slider(ui.is_enabled(), f64::from(shown) * 100.0, label));
    ui.ctx().accesskit_node_builder(response.id, |node| {
        use egui::accesskit::Action;
        node.set_min_numeric_value(0.0);
        node.set_max_numeric_value(100.0);
        node.set_numeric_value_step(f64::from(step) * 100.0);
        node.add_action(Action::SetValue);
        if shown > 0.0 {
            node.add_action(Action::Decrement);
        }
        if shown < 1.0 {
            node.add_action(Action::Increment);
        }
    });
    let active = response.hovered()
        || response.has_focus()
        || response.dragged()
        || dragging_value.is_some();
    (event, shown, active)
}

/// A tab-like chip row: returns the newly selected index, if any.
pub fn chips<T: PartialEq + Copy>(
    ui: &mut Ui,
    palette: &Palette,
    options: &[(T, &str)],
    current: T,
) -> Option<T> {
    let mut selected = None;
    let id = ui.next_auto_id();
    chip_row(ui, id, palette.window, |ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        for (value, label) in options {
            let chip = theme::soft_button(ui, palette, None, label, *value == current);
            if chip.clicked() {
                chip.scroll_to_me(None);
                selected = Some(*value);
            }
        }
    });
    selected
}

/// Chips for a list of any length, such as installed skins: they wrap onto as
/// many rows as they need, so every choice is in sight.
pub fn wrapped_chips<T: PartialEq + Copy>(
    ui: &mut Ui,
    palette: &Palette,
    options: &[(T, &str)],
    current: T,
) -> Option<T> {
    let mut selected = None;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        for (value, label) in options {
            if theme::soft_button(ui, palette, None, label, *value == current).clicked() {
                selected = Some(*value);
            }
        }
    });
    selected
}

/// Chips in groups, each group a paragraph of its own with a hairline
/// between it and the next; an empty group takes no room. Each group wraps
/// onto as many rows as it needs.
pub fn chip_groups<T: PartialEq + Copy>(
    ui: &mut Ui,
    palette: &Palette,
    groups: &[Vec<(T, &str)>],
    current: T,
) -> Option<T> {
    let mut selected = None;
    let mut first = true;
    for group in groups.iter().filter(|group| !group.is_empty()) {
        if !first {
            ui.add_space(7.0);
            let y = ui.cursor().top();
            ui.painter().hline(
                ui.max_rect().x_range(),
                y,
                egui::Stroke::new(0.5, palette.outline),
            );
            ui.add_space(8.0);
        }
        first = false;
        if let Some(value) = wrapped_chips(ui, palette, group, current) {
            selected = Some(value);
        }
    }
    selected
}

/// How wide the fade over a chip row's clipped edge is.
const CHIP_FADE: f32 = 24.0;

/// One row of chips that scrolls when it overflows. It draws no scroll bar,
/// which has no room of its own and would lie over the chips: the clipped
/// chip and a fade into `fill` say there is more. A plain mouse wheel scrolls
/// the row, since most mice have no sideways wheel.
pub fn chip_row(
    ui: &mut Ui,
    id: egui::Id,
    fill: egui::Color32,
    add_contents: impl FnOnce(&mut Ui),
) {
    let row = ui
        .scope(|ui| {
            ui.style_mut().always_scroll_the_only_direction = true;
            egui::ScrollArea::horizontal()
                .id_salt(id)
                .animated(false)
                .auto_shrink([false, true])
                .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
                .show(ui, |ui| {
                    ui.horizontal(add_contents);
                })
        })
        .inner;
    let rect = row.inner_rect;
    if row.content_size.x > rect.width() + 0.5 {
        // It scrolls: a sideways drag on it is its own, not the panes'.
        crate::ui::phone::panes::keeps_sideways(ui.ctx(), rect);
    }
    let hidden = row.content_size.x - row.state.offset.x - rect.width();
    if hidden > 0.5 {
        let fade = Rect::from_min_max(pos2(rect.right() - CHIP_FADE, rect.top()), rect.max);
        let mut mesh = egui::Mesh::default();
        mesh.colored_vertex(fade.left_top(), egui::Color32::TRANSPARENT);
        mesh.colored_vertex(fade.right_top(), fill);
        mesh.colored_vertex(fade.right_bottom(), fill);
        mesh.colored_vertex(fade.left_bottom(), egui::Color32::TRANSPARENT);
        mesh.add_triangle(0, 1, 2);
        mesh.add_triangle(0, 2, 3);
        ui.painter().add(egui::Shape::mesh(mesh));
    }
}

/// A text input with the native clipboard actions and a selection-aware menu.
pub fn text_edit(ui: &mut Ui, locale: Locale, edit: egui::TextEdit<'_>) -> egui::Response {
    text_edit_with_menu(ui, locale, edit, None)
}

/// [`text_edit`] with `more` at the end of its menu, after a separator: a
/// field has only the one menu.
pub fn text_edit_with_menu(
    ui: &mut Ui,
    locale: Locale,
    edit: egui::TextEdit<'_>,
    more: Option<&mut dyn FnMut(&mut Ui)>,
) -> egui::Response {
    let mut output = edit.show(ui);
    let response = &output.response;
    let selection_id = response.id.with("edit-menu-selection");
    // egui moves the caret on any mouse-button press and clears a selection
    // when a popup takes focus. Keep the field's previous selection while its
    // edit menu is opening or open.
    let keep_selection = response.context_menu_opened()
        || response.secondary_clicked()
        || (response.contains_pointer()
            && ui.input(|input| input.pointer.button_pressed(egui::PointerButton::Secondary)));
    if keep_selection {
        if let Some(range) = ui.data(|data| data.get_temp::<egui::text::CCursorRange>(selection_id))
        {
            output.state.cursor.set_char_range(Some(range));
            output.state.clone().store(ui.ctx(), response.id);
        }
    } else if let Some(range) = output.state.cursor.char_range() {
        ui.data_mut(|data| data.insert_temp(selection_id, range));
    }
    let selected = output
        .state
        .cursor
        .char_range()
        .is_some_and(|range| !range.is_empty());
    response.context_menu(|ui| {
        for (label, enabled, command) in [
            (
                gettext(locale, "Cut"),
                selected,
                egui::ViewportCommand::RequestCut,
            ),
            (
                gettext(locale, "Copy"),
                selected,
                egui::ViewportCommand::RequestCopy,
            ),
            (
                gettext(locale, "Paste"),
                true,
                egui::ViewportCommand::RequestPaste,
            ),
        ] {
            if ui
                .add_enabled(enabled, egui::Button::new(label.as_ref()))
                .clicked()
            {
                // Menu clicks take focus. Restore this field before the native
                // integration delivers the clipboard event on the next frame.
                response.request_focus();
                ui.ctx().send_viewport_cmd(command);
                ui.close();
            }
        }
        ui.separator();
        if ui.button(gettext(locale, "Select all").as_ref()).clicked() {
            let end = output.galley.job.text.chars().count();
            output
                .state
                .cursor
                .set_char_range(Some(egui::text::CCursorRange::two(
                    egui::text::CCursor::new(0),
                    egui::text::CCursor::new(end),
                )));
            output.state.clone().store(ui.ctx(), response.id);
            response.request_focus();
            ui.close();
        }
        if let Some(more) = more {
            ui.separator();
            more(ui);
        }
    });
    output.response.response
}

/// A text field with a leading search icon.
pub fn search_field(
    ui: &mut Ui,
    palette: &Palette,
    locale: Locale,
    id: egui::Id,
    text: &mut String,
    hint: &str,
    width: f32,
) -> egui::Response {
    let height = 34.0;
    let (rect, _) = ui.allocate_exact_size(vec2(width, height), Sense::hover());
    let has_focus = ui.memory(|memory| memory.has_focus(id));
    let fill = if has_focus {
        palette.surface_hover
    } else {
        palette.surface
    };
    ui.painter().rect_filled(rect, height / 2.0, fill);
    if has_focus {
        ui.painter().rect_stroke(
            rect,
            height / 2.0,
            Stroke::new(1.5, palette.text.gamma_multiply(0.6)),
            egui::StrokeKind::Inside,
        );
    }
    let icon_rect =
        Rect::from_center_size(pos2(rect.left() + 18.0, rect.center().y), Vec2::splat(16.0));
    Icon::Search
        .image(palette.secondary, 16.0)
        .paint_at(ui, icon_rect);
    let field_rect = Rect::from_min_max(
        pos2(rect.left() + 34.0, rect.top() + 1.0),
        pos2(rect.right() - 30.0, rect.bottom() - 1.0),
    );
    let mut child = ui.new_child(
        UiBuilder::new()
            .max_rect(field_rect)
            .layout(Layout::left_to_right(Align::Center)),
    );
    // A right-to-left query is shown in reading order. The glyphs stay in
    // the buffer's order, flagged by direction, so the caret follows them.
    let text_color = palette.text;
    let mut layouter = |ui: &egui::Ui, buffer: &dyn egui::TextBuffer, _wrap_width: f32| {
        let mut galley = ui
            .painter()
            .layout_job(egui::text::LayoutJob::simple_singleline(
                buffer.as_str().to_owned(),
                theme::regular(14.0),
                text_color,
            ));
        crate::bidi::reorder(&mut galley);
        galley
    };
    let response = text_edit(
        &mut child,
        locale,
        egui::TextEdit::singleline(text)
            .id(id)
            .hint_text(egui::RichText::new(hint).color(palette.dim))
            .font(theme::regular(14.0))
            .text_color(palette.text)
            .frame(egui::Frame::NONE)
            .desired_width(field_rect.width())
            .vertical_align(Align::Center)
            .layouter(&mut layouter),
    );
    ui.ctx()
        .accesskit_node_builder(response.id, |node| node.set_label(hint));
    if !text.is_empty() {
        // The box must fit what `theme::icon_button` allocates around the
        // glyph; a smaller child makes egui clamp its centered layout to
        // the child's top edge, dropping the glyph below the midline.
        let clear_size = 15.0;
        let clear_rect = Rect::from_center_size(
            pos2(rect.right() - 17.0, rect.center().y),
            Vec2::splat(clear_size + theme::ICON_BUTTON_PAD),
        );
        let mut clear = ui.new_child(
            UiBuilder::new()
                .max_rect(clear_rect)
                .layout(Layout::centered_and_justified(egui::Direction::LeftToRight)),
        );
        if theme::icon_button(
            &mut clear,
            Icon::X,
            clear_size,
            palette.secondary,
            palette.text,
            &gettext(locale, "Clear"),
        )
        .clicked()
        {
            text.clear();
            ui.memory_mut(|memory| memory.request_focus(id));
        }
    }
    response
}

/// A toggle drawn as a switch.
pub fn switch(ui: &mut Ui, palette: &Palette, label: &str, on: &mut bool) -> egui::Response {
    let size = vec2(40.0, 22.0);
    let (rect, mut response) = ui.allocate_exact_size(size, Sense::click());
    if response.clicked() {
        *on = !*on;
        response.mark_changed();
    }
    if ui.is_rect_visible(rect) {
        let t = ui.ctx().animate_bool(response.id, *on);
        let fill = egui::lerp(
            egui::Rgba::from(palette.surface_active)..=egui::Rgba::from(palette.accent),
            t,
        );
        ui.painter()
            .rect_filled(rect, rect.height() / 2.0, Color32::from(fill));
        let knob_x = egui::lerp(rect.left() + 11.0..=rect.right() - 11.0, t);
        ui.painter()
            .circle_filled(pos2(knob_x, rect.center().y), 8.0, Color32::WHITE);
    }
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::WidgetType::Checkbox, ui.is_enabled(), *on, label)
    });
    theme::focus_ring(ui, &response);
    response
}

/// The website of Spotifast's author, linked from the credit line.
pub const AUTHOR_URL: &str = "https://paolino.me";

/// Sirensong's license, in full, in its repository.
pub fn license_url() -> String {
    format!("{}/blob/main/LICENSE", crate::updates::REPOSITORY)
}

/// A link in the credit line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CreditLink {
    /// The original author's name: their website.
    Author,
    /// Read the license: the license in full.
    License,
}

/// The credit line, with the original author's name: "Based on Spotifast
/// 0.17.3 by Carmine Paolino, under the MIT License." Read the license.
pub fn credit_sentence(locale: Locale) -> String {
    // Translators: The credit at the end of About. Spotifast is the app Sirensong grew from: keep its name, {version} (such as 0.17.3) and "MIT License" as they are. {name} is replaced by its author's name, shown as a link.
    gettext(
        locale,
        "Based on Spotifast {version} by {name}, under the MIT License.",
    )
    .replace("{version}", env!("CARGO_PKG_VERSION"))
}

/// The original author's name, as the credit line shows it.
pub const AUTHOR_NAME: &str = "Carmine Paolino";

/// The credit line, small, with the original author's name linking to
/// [`AUTHOR_URL`] and a link to the license. Returns the link clicked.
pub fn credit(ui: &mut Ui, palette: &Palette, locale: Locale) -> Option<CreditLink> {
    let sentence = credit_sentence(locale);
    let (before, after) = sentence.split_once("{name}").unwrap_or((&sentence, ""));
    // Translators: A link at the end of the credit in About: opens the license in full.
    let read_license = gettext(locale, "Read the license");
    let mut clicked = None;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        theme::text(ui, before, theme::regular(12.5), palette.secondary);
        if theme::link(ui, AUTHOR_NAME, theme::medium(12.5), palette.text)
            .on_hover_text(AUTHOR_URL)
            .clicked()
        {
            clicked = Some(CreditLink::Author);
        }
        if !after.is_empty() {
            theme::text(ui, after, theme::regular(12.5), palette.secondary);
        }
        theme::text(ui, "  ", theme::regular(12.5), palette.secondary);
        if theme::link(ui, read_license.as_ref(), theme::medium(12.5), palette.text)
            .on_hover_text(license_url())
            .clicked()
        {
            clicked = Some(CreditLink::License);
        }
    });
    clicked
}

/// The width a settings row keeps for its control: switches, fields and
/// buttons fit in it.
const SETTING_CONTROL_WIDTH: f32 = 260.0;

/// The narrowest a settings row's text may get beside its control before
/// the control moves below it.
const SETTING_TEXT_MIN_WIDTH: f32 = 140.0;

/// A labelled row in a settings section.
pub fn setting_row(
    ui: &mut Ui,
    palette: &Palette,
    label: &str,
    description: &str,
    control: impl FnOnce(&mut Ui),
) {
    setting_row_sized(ui, palette, label, description, 0.0, control);
}

/// A settings row that only says something: with nothing to lay out beside
/// or under the text, a narrow window leaves no gap where a control would go.
pub fn setting_note(ui: &mut Ui, palette: &Palette, label: &str, description: &str) {
    theme::text(ui, label, theme::medium(14.0), palette.text);
    ui.add(
        egui::Label::new(
            egui::RichText::new(description)
                .font(theme::regular(12.5))
                .color(palette.secondary),
        )
        .wrap(),
    );
    ui.add_space(10.0);
}

/// A settings row whose control needs `control_width` points, such as a
/// row of choices. Its text wraps before a control wider than usual, and
/// in a window too narrow for both, any control goes on its own line below
/// the text. The width comes from the caller, not from the last frame, so
/// the layout never has to settle.
pub fn setting_row_sized(
    ui: &mut Ui,
    palette: &Palette,
    label: &str,
    description: &str,
    control_width: f32,
    control: impl FnOnce(&mut Ui),
) {
    let reserved = (control_width + 16.0).max(SETTING_CONTROL_WIDTH);
    let text = |ui: &mut Ui| {
        theme::text(ui, label, theme::medium(14.0), palette.text);
        if !description.is_empty() {
            ui.add(
                egui::Label::new(
                    egui::RichText::new(description)
                        .font(theme::regular(12.5))
                        .color(palette.secondary),
                )
                .wrap(),
            );
        }
    };
    if ui.available_width() - reserved < SETTING_TEXT_MIN_WIDTH {
        ui.vertical(|ui| {
            text(ui);
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.with_layout(Layout::right_to_left(Align::Center), control);
            });
        });
    } else {
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                // A frame can arrive before the window has its size (a
                // fullscreen request on Wayland answers a frame late), so
                // never go negative.
                ui.set_width((ui.available_width() - reserved).max(0.0));
                text(ui);
            });
            ui.with_layout(Layout::right_to_left(Align::Center), control);
        });
    }
    ui.add_space(10.0);
}

/// A labelled text field: the caption sits above the box.
pub fn labeled_field(
    ui: &mut Ui,
    palette: &Palette,
    locale: Locale,
    label: &str,
    value: &mut String,
    hint: &str,
    password: bool,
) -> egui::Response {
    let response = ui
        .vertical(|ui| {
            theme::text(ui, label, theme::medium(13.0), palette.text);
            ui.add_space(6.0);
            Frame::new()
                .fill(palette.surface)
                .corner_radius(CornerRadius::same(8))
                .inner_margin(Margin::symmetric(12, 10))
                .show(ui, |ui| {
                    text_edit(
                        ui,
                        locale,
                        egui::TextEdit::singleline(value)
                            .hint_text(egui::RichText::new(hint).color(palette.dim))
                            .font(theme::regular(14.0))
                            .password(password)
                            .frame(egui::Frame::NONE)
                            .desired_width(ui.available_width()),
                    )
                })
                .inner
        })
        .inner;
    ui.ctx()
        .accesskit_node_builder(response.id, |node| node.set_label(label));
    response
}

/// Host, port, username, and password in two columns.
pub fn proxy_manual_form(
    ui: &mut Ui,
    palette: &Palette,
    locale: Locale,
    host: &mut String,
    port: &mut String,
    username: &mut String,
    password: &mut String,
) -> bool {
    let mut changed = false;
    let mut address_changed = false;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 12.0;
        let half = ((ui.available_width() - 12.0) / 2.0).max(80.0);
        ui.vertical(|ui| {
            ui.set_width(half);
            if labeled_field(
                ui,
                palette,
                locale,
                &gettext(locale, "Host"),
                host,
                "127.0.0.1",
                false,
            )
            .changed()
            {
                changed = true;
                address_changed = true;
            }
        });
        ui.vertical(|ui| {
            ui.set_width(half);
            if labeled_field(
                ui,
                palette,
                locale,
                &gettext(locale, "Port"),
                port,
                "1080",
                false,
            )
            .changed()
            {
                changed = true;
                address_changed = true;
            }
        });
    });
    ui.add_space(10.0);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 12.0;
        let half = ((ui.available_width() - 12.0) / 2.0).max(80.0);
        ui.vertical(|ui| {
            ui.set_width(half);
            let label = gettext(locale, "Username");
            if labeled_field(ui, palette, locale, &label, username, &label, false).changed() {
                changed = true;
                address_changed = true;
            }
        });
        ui.vertical(|ui| {
            ui.set_width(half);
            if address_changed {
                password.clear();
            }
            let label = gettext(locale, "Password");
            if labeled_field(ui, palette, locale, &label, password, &label, true).changed() {
                changed = true;
            }
        });
    });
    changed
}

pub fn proxy_scope_note(
    ui: &mut Ui,
    palette: &Palette,
    locale: Locale,
    mode: crate::settings::ProxyMode,
) {
    let note = match mode {
        crate::settings::ProxyMode::Http => gettext(
            locale,
            "Proxy login applies to Web requests. Local playback uses this proxy only without a login.",
        ),
        crate::settings::ProxyMode::Socks => gettext(
            locale,
            "Spotify hostnames are resolved by the proxy. Local playback connects directly.",
        ),
        crate::settings::ProxyMode::Off | crate::settings::ProxyMode::System => return,
    };
    ui.add(
        egui::Label::new(
            egui::RichText::new(note)
                .font(theme::regular(13.0))
                .color(palette.secondary),
        )
        .wrap(),
    );
}

#[cfg(test)]
mod playing_cover_tests {
    use super::*;

    /// The last song's cover stands in for the next one's only right after
    /// the change: not for a song without art, not after a gap, and not for
    /// good when the new cover cannot be had.
    #[test]
    fn the_last_songs_cover_stands_in_only_for_a_moment() {
        let shown = ShownCover {
            url: std::sync::Arc::from("https://i.scdn.co/image/a"),
            seen: 10.0,
        };
        let next = Some("https://i.scdn.co/image/c");
        assert_eq!(
            stand_in(Some(&shown), next, 10.5).as_deref(),
            Some("https://i.scdn.co/image/a")
        );
        assert_eq!(
            stand_in(Some(&shown), None, 10.5),
            None,
            "a song without art"
        );
        assert_eq!(
            stand_in(Some(&shown), Some("https://i.scdn.co/image/a"), 10.5),
            None
        );
        assert_eq!(
            stand_in(Some(&shown), next, 10.0 + PLAYING_COVER_HOLD),
            None,
            "too late"
        );
        assert_eq!(stand_in(None, next, 10.5), None);
    }
}

/// How [`copyable_text`] fits text wider than its row.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CopyFit {
    /// The text wraps, and a narrow column puts the button under it, so
    /// all of it stays readable (a redirect address to type elsewhere).
    Wrap,
    /// One line, cut off with an ellipsis and shown whole on hover, with
    /// the button always beside it (a command to paste).
    OneLine,
}

/// Text to paste somewhere else, such as a redirect address or a command,
/// in monospace, with a Copy button that says Copied for a moment. `fit`
/// says what happens when it is wider than the row; Copy always copies all
/// of it.
pub fn copyable_text(
    ui: &mut egui::Ui,
    palette: &Palette,
    locale: Locale,
    id: egui::Id,
    text: &str,
    size: f32,
    fit: CopyFit,
) {
    const GAP: f32 = 8.0;
    // The Frame's inner margin, on both sides.
    const MARGIN: f32 = 20.0;
    let now = ui.input(|input| input.time);
    let copied = ui
        .data(|data| data.get_temp::<f64>(id))
        .is_some_and(|at| now - at < 2.0);
    let copy = gettext(locale, "Copy");
    // Translators: shown on the Copy button for a moment after it copied.
    let copied_label = gettext(locale, "Copied");
    let body = |ui: &mut egui::Ui, room: Option<f32>| {
        Frame::new()
            .fill(palette.surface)
            .corner_radius(CornerRadius::same(6))
            .inner_margin(Margin::symmetric(10, 6))
            .show(ui, |ui| {
                let label = egui::Label::new(
                    egui::RichText::new(text)
                        .font(egui::FontId::monospace(size))
                        .color(palette.text),
                )
                .selectable(true);
                match room {
                    Some(room) => {
                        ui.set_max_width(room);
                        ui.add(label.truncate());
                    }
                    None => {
                        ui.add(label);
                    }
                }
            });
        let label = if copied {
            copied_label.clone()
        } else {
            copy.clone()
        };
        if theme::pill_button(ui, palette, &label, false).clicked() {
            ui.ctx().copy_text(text.to_owned());
            ui.data_mut(|data| data.insert_temp(id, now));
        }
    };
    match fit {
        CopyFit::Wrap => {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(GAP, 6.0);
                body(ui, None);
            });
        }
        CopyFit::OneLine => {
            // Room for the wider of the two labels, so the text keeps its
            // width when the button says Copied. pill_button pads 18 points
            // a side.
            let button = [&copy, &copied_label]
                .iter()
                .map(|label| {
                    ui.painter()
                        .layout_no_wrap(label.to_string(), theme::semibold(13.0), palette.text)
                        .size()
                        .x
                })
                .fold(0.0, f32::max)
                + 36.0;
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(GAP, 6.0);
                let room = (ui.available_width() - button - GAP - MARGIN).max(40.0);
                body(ui, Some(room));
            });
        }
    }
    if copied {
        ui.ctx()
            .request_repaint_after(std::time::Duration::from_millis(500));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::{App, AppOptions};
    use crate::model::{Action, Page};
    use crate::paths::AppDirs;
    use crate::settings::Settings;

    /// A folder's picture is a circle only when its corners meet: a
    /// rounded square on a zoomed map, its corners past what egui draws,
    /// stays a rounded square (round 182).
    #[test]
    fn a_picture_is_a_circle_only_when_its_corners_meet() {
        use PictureShape::{Circle, Rounded};
        assert_eq!(picture_shape(Vec2::splat(40.0), 6.0), Rounded(6));
        assert_eq!(picture_shape(Vec2::splat(40.0), 20.0), Rounded(20));
        assert_eq!(picture_shape(Vec2::splat(40.0), 90.0), Rounded(20));
        // At zoom: a rounded node of 1000 pixels with corners of 150.
        assert_eq!(picture_shape(Vec2::splat(1000.0), 150.0), Rounded(127));
        assert_eq!(picture_shape(Vec2::splat(1000.0), 499.0), Rounded(127));
        // A circle of the same size.
        assert_eq!(picture_shape(Vec2::splat(1000.0), 500.0), Circle(500.0));
        assert_eq!(picture_shape(Vec2::splat(1000.0), 499.6), Circle(499.6));
        assert_eq!(picture_shape(vec2(1000.0, 600.0), 900.0), Circle(300.0));
        assert_eq!(picture_shape(Vec2::ZERO, 10.0), Rounded(0));
    }

    fn checks_opened(liked: bool) -> PlaylistChecks {
        PlaylistChecks {
            uri: "spotify:track:a".into(),
            liked,
            liked_at_open: liked,
            holding: Default::default(),
            unread: Default::default(),
            chosen: Default::default(),
        }
    }

    /// The like comes (or becomes known) while the checklist is open and
    /// only a playlist is ticked: Done leaves Liked Songs alone, both ways.
    #[test]
    fn done_leaves_a_like_that_changed_while_the_checklist_was_open() {
        for liked in [false, true] {
            let mut checks = checks_opened(liked);
            checks.toggle("p1");
            assert_eq!(checks.mark("p1"), Mark::Checked);
            for saved_now in [false, true] {
                assert!(
                    checks.saved_change("spotify:track:a", saved_now).is_none(),
                    "opened {liked}, now {saved_now}"
                );
            }
        }
        // Unticking Liked Songs unlikes a liked song, once.
        let mut checks = checks_opened(true);
        checks.liked = false;
        assert!(matches!(
            checks.saved_change("spotify:track:a", true),
            Some(Action::ToggleSaved(uri)) if uri == "spotify:track:a"
        ));
        assert!(checks.saved_change("spotify:track:a", false).is_none());
        // Ticking it likes a song not yet liked.
        let mut checks = checks_opened(false);
        checks.liked = true;
        assert!(matches!(
            checks.saved_change("spotify:track:a", false),
            Some(Action::ToggleSaved(_))
        ));
        assert!(checks.saved_change("spotify:track:a", true).is_none());
    }

    #[test]
    fn the_moving_seek_bar_keeps_the_song_far_off_and_calms_under_the_pointer() {
        // Far from the playhead, the song's own bar.
        assert_eq!(strip_height(0.4, 1.0, 0.0, false), 0.4);
        // At the playhead, the sound: quiet low, loud high.
        assert!(strip_height(0.4, 0.0, 1.0, false) < 0.2);
        assert!(strip_height(0.4, 1.0, 1.0, false) > 0.95);
        // Under the pointer, most of the motion stays out.
        let calm = strip_height(0.4, 1.0, 1.0, true);
        assert!((calm - 0.4).abs() < 0.25, "{calm}");
        assert!(calm > 0.4);
        // Never past the bar.
        assert!(strip_height(1.0, 5.0, 1.0, false) <= 1.0);
    }

    #[test]
    fn the_moving_seek_bar_settles_over_a_few_frames_after_a_pause() {
        let mut app = test_app();
        // As if it had been playing: the bands lifted.
        let sound: Vec<f32> = (0..crate::vis::WIDE_SAMPLES)
            .map(|i| (i as f32 * 0.05).sin() * 0.8)
            .collect();
        app.player_bar_analyser
            .step(&sound, std::time::Instant::now());
        assert!(!app.player_bar_analyser.settled());
        let mut frames = 0;
        let mut last = f32::MAX;
        while crate::ui::player_bar::strip_step(&mut app, false) {
            let levels = app.strip_levels.clone().expect("bands while settling");
            let loudest = levels.iter().copied().fold(0.0, f32::max);
            assert!(loudest <= last + 1e-6, "only falls: {loudest} after {last}");
            last = loudest;
            frames += 1;
            assert!(frames < 400, "settles");
            std::thread::sleep(std::time::Duration::from_millis(8));
        }
        assert!(frames > 3, "falls over frames, not at once: {frames}");
        assert!(app.strip_levels.is_none());
        // At rest it asks for nothing.
        assert!(!crate::ui::player_bar::strip_step(&mut app, false));
        app.backend.shutdown();
    }

    #[test]
    fn the_moving_seek_bar_asks_fewer_frames_behind_a_game() {
        use crate::ui::player_bar::strip_fps;
        assert_eq!(strip_fps(Some(144), true), Some(144));
        assert_eq!(strip_fps(Some(144), false), Some(30));
        assert_eq!(strip_fps(Some(0), false), Some(30));
        assert_eq!(strip_fps(Some(20), false), Some(20));
        assert_eq!(strip_fps(None, false), None);
    }

    #[test]
    fn a_menu_opens_beside_its_button_away_from_the_nearest_edges() {
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1600.0, 900.0));
        let at =
            |x: f32, y: f32| egui::Rect::from_min_size(egui::pos2(x, y), egui::vec2(36.0, 36.0));
        // In the title bar at the right: below it, its right edge lined up.
        let (point, corner) = beside(at(1400.0, 6.0), screen);
        assert_eq!(corner, egui::Align2::RIGHT_TOP);
        assert_eq!(point, egui::pos2(1436.0, 42.0 + MENU_GAP));
        // In the player bar at the right: above it.
        let (point, corner) = beside(at(1500.0, 840.0), screen);
        assert_eq!(corner, egui::Align2::RIGHT_BOTTOM);
        assert_eq!(point, egui::pos2(1536.0, 840.0 - MENU_GAP));
        // At the left, top and bottom: lined up with its left edge.
        assert_eq!(
            beside(at(20.0, 6.0), screen),
            (egui::pos2(20.0, 42.0 + MENU_GAP), egui::Align2::LEFT_TOP)
        );
        assert_eq!(
            beside(at(20.0, 840.0), screen),
            (
                egui::pos2(20.0, 840.0 - MENU_GAP),
                egui::Align2::LEFT_BOTTOM
            )
        );
    }

    #[test]
    fn editing_a_proxy_endpoint_clears_its_password_but_password_entry_is_preserved() {
        for label in ["Host", "Port", "Username", "Password"] {
            let ctx = egui::Context::default();
            ctx.enable_accesskit();
            theme::install(&ctx);
            let mut fields = [
                "127.0.0.1".to_string(),
                "8080".into(),
                "dummy-user".into(),
                "dummy-password".into(),
            ];
            let mut frame = |events| {
                let mut output = ctx.run_ui(
                    egui::RawInput {
                        screen_rect: Some(Rect::from_min_size(
                            egui::Pos2::ZERO,
                            vec2(600.0, 400.0),
                        )),
                        events,
                        ..Default::default()
                    },
                    |ui| {
                        let [host, port, username, password] = &mut fields;
                        proxy_manual_form(
                            ui,
                            &Palette::dark(),
                            Locale::English,
                            host,
                            port,
                            username,
                            password,
                        );
                    },
                );
                output.textures_delta.clear();
                output
            };
            let tree = frame(vec![]).platform_output.accesskit_update.unwrap();
            let target = tree
                .nodes
                .iter()
                .find(|(_, node)| {
                    node.label() == Some(label)
                        && matches!(
                            node.role(),
                            egui::accesskit::Role::TextInput | egui::accesskit::Role::PasswordInput
                        )
                })
                .expect("labeled proxy field")
                .0;
            frame(vec![egui::Event::AccessKitActionRequest(
                egui::accesskit::ActionRequest {
                    target_tree: egui::accesskit::TreeId::ROOT,
                    target_node: target,
                    action: egui::accesskit::Action::Focus,
                    data: None,
                },
            )]);
            frame(vec![egui::Event::Text("x".into())]);
            if label == "Password" {
                assert!(fields[3].contains("dummy-password"));
                assert!(fields[3].contains('x'));
            } else {
                assert!(
                    fields[3].is_empty(),
                    "{label} must clear the previous endpoint's password"
                );
            }
        }
    }

    struct TextMenu {
        ctx: egui::Context,
        text: String,
        multiline: bool,
        response: Option<egui::Response>,
    }

    impl TextMenu {
        fn new(multiline: bool) -> Self {
            let ctx = egui::Context::default();
            ctx.enable_accesskit();
            theme::install(&ctx);
            let mut menu = Self {
                ctx,
                text: "Björk 音楽".into(),
                multiline,
                response: None,
            };
            menu.frame(vec![]);
            menu
        }

        fn frame(&mut self, events: Vec<egui::Event>) -> egui::FullOutput {
            let mut output = self.ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(600.0, 400.0))),
                    events,
                    ..Default::default()
                },
                |ui| {
                    self.response = Some(if self.multiline {
                        text_edit(
                            ui,
                            Locale::English,
                            egui::TextEdit::multiline(&mut self.text).id_source("edit"),
                        )
                    } else {
                        search_field(
                            ui,
                            &Palette::dark(),
                            Locale::English,
                            egui::Id::new("edit"),
                            &mut self.text,
                            "Search",
                            300.0,
                        )
                    });
                },
            );
            output.textures_delta.clear();
            output
        }

        fn select(&mut self, start: usize, end: usize) {
            self.response.as_ref().unwrap().request_focus();
            self.frame(vec![]);
            let response = self.response.as_ref().unwrap();
            let mut state = egui::TextEdit::load_state(&self.ctx, response.id).unwrap();
            state
                .cursor
                .set_char_range(Some(egui::text::CCursorRange::two(
                    egui::text::CCursor::new(start),
                    egui::text::CCursor::new(end),
                )));
            state.store(&self.ctx, response.id);
            response.request_focus();
            self.frame(vec![]);
        }

        fn open(&mut self) -> egui::accesskit::TreeUpdate {
            let pos = self.response.as_ref().unwrap().rect.center();
            self.frame(vec![
                egui::Event::PointerMoved(pos),
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Secondary,
                    pressed: true,
                    modifiers: egui::Modifiers::NONE,
                },
            ]);
            self.frame(vec![egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Secondary,
                pressed: false,
                modifiers: egui::Modifiers::NONE,
            }]);
            self.frame(vec![]).platform_output.accesskit_update.unwrap()
        }

        fn choose(&mut self, label: &str) -> egui::FullOutput {
            let tree = self.open();
            let (target, node) = tree
                .nodes
                .iter()
                .find(|(_, node)| node.label() == Some(label))
                .expect(label);
            assert!(!node.is_disabled(), "{label} is disabled");
            self.frame(vec![egui::Event::AccessKitActionRequest(
                egui::accesskit::ActionRequest {
                    target_tree: egui::accesskit::TreeId::ROOT,
                    target_node: *target,
                    action: egui::accesskit::Action::Click,
                    data: None,
                },
            )])
        }
    }

    #[test]
    fn text_menu_preserves_selection_and_uses_native_clipboard_events() {
        for multiline in [false, true] {
            let mut menu = TextMenu::new(multiline);
            menu.select(6, 8);
            let output = menu.choose("Copy");
            assert!(
                output.viewport_output[&egui::ViewportId::ROOT]
                    .commands
                    .contains(&egui::ViewportCommand::RequestCopy)
            );
            // The native integration delivers these events after reading the
            // clipboard. Keep tests independent of the user's real clipboard.
            let output = menu.frame(vec![egui::Event::Copy]);
            assert!(
                output
                    .platform_output
                    .commands
                    .contains(&egui::OutputCommand::CopyText("音楽".into()))
            );
            assert_eq!(menu.text, "Björk 音楽");

            let output = menu.choose("Cut");
            assert!(
                output.viewport_output[&egui::ViewportId::ROOT]
                    .commands
                    .contains(&egui::ViewportCommand::RequestCut)
            );
            menu.frame(vec![egui::Event::Cut]);
            assert_eq!(menu.text, "Björk ");
            assert!(menu.response.as_ref().unwrap().changed());

            menu.frame(vec![egui::Event::Key {
                key: egui::Key::Z,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::COMMAND,
            }]);
            assert_eq!(menu.text, "Björk 音楽", "menu edits keep keyboard undo");

            menu.select(0, 5);
            let output = menu.choose("Paste");
            assert!(
                output.viewport_output[&egui::ViewportId::ROOT]
                    .commands
                    .contains(&egui::ViewportCommand::RequestPaste)
            );
            menu.frame(vec![egui::Event::Paste("新しい".into())]);
            assert_eq!(menu.text, "新しい 音楽");
            assert!(menu.response.as_ref().unwrap().changed());

            menu.choose("Select all");
            menu.frame(vec![egui::Event::Text("replacement".into())]);
            assert_eq!(menu.text, "replacement");
            assert!(menu.response.as_ref().unwrap().has_focus());
        }
    }

    #[test]
    fn text_menu_disables_cut_and_copy_without_a_selection() {
        let mut menu = TextMenu::new(false);
        menu.select(2, 2);
        let tree = menu.open();
        for label in ["Cut", "Copy"] {
            let (_, node) = tree
                .nodes
                .iter()
                .find(|(_, node)| node.label() == Some(label))
                .unwrap();
            assert!(node.is_disabled(), "{label} needs a selection");
        }
    }

    /// The clear button sits on the search pill's midline. The button
    /// allocates its glyph plus [`theme::ICON_BUTTON_PAD`] on every side,
    /// so the box handed to it must be that wide: in a tighter one egui
    /// clamps the centered layout to the box's top edge and the glyph
    /// lands below the midline.
    #[test]
    fn the_clear_button_sits_on_the_search_pill_midline() {
        use egui::accesskit::Role;
        let ctx = egui::Context::default();
        ctx.enable_accesskit();
        theme::install(&ctx);
        let mut text = "michael".to_string();
        let mut output = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(600.0, 400.0))),
                ..Default::default()
            },
            |ui| {
                search_field(
                    ui,
                    &Palette::dark(),
                    Locale::English,
                    egui::Id::new("clear-midline"),
                    &mut text,
                    "Search",
                    300.0,
                );
            },
        );
        output.textures_delta.clear();
        let tree = output
            .platform_output
            .accesskit_update
            .expect("screen-reader tree");
        let midline = |label: &str, role: Role| {
            let bounds = tree
                .nodes
                .iter()
                .find(|(_, node)| node.label() == Some(label) && node.role() == role)
                .unwrap_or_else(|| panic!("missing {label:?} {role:?}"))
                .1
                .bounds()
                .expect("bounds");
            (bounds.y0 + bounds.y1) / 2.0
        };
        let field = midline("Search", Role::TextInput);
        let clear = midline("Clear", Role::Button);
        assert!(
            (field - clear).abs() < 0.6,
            "the clear button must sit on the search pill's midline: got {clear}, expected {field}"
        );
    }

    fn test_app() -> App {
        let root = std::env::temp_dir().join(format!(
            "spotifast-virtual-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .expect("clock")
                .as_nanos()
        ));
        App::new(
            &crate::backend::Waker::default(),
            AppDirs {
                config: root.join("config"),
                state: root.join("state"),
                cache: root.join("cache"),
            },
            Settings::default(),
            AppOptions {
                media_controls: false,
                restore_sign_in: false,
                tray: false,
                autostart: false,
            },
        )
    }

    fn run_on(
        ctx: &egui::Context,
        size: Vec2,
        clip: Rect,
        events: Vec<egui::Event>,
        mut f: impl FnMut(&mut Ui),
    ) {
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), size)),
            events,
            ..Default::default()
        };
        let mut output = ctx.run_ui(input, |ui| {
            ui.set_clip_rect(clip);
            f(ui);
        });
        output.textures_delta.clear();
    }

    #[test]
    fn thin_slider_responds_on_press_and_commits_without_movement() {
        for enabled in [true, false] {
            let ctx = egui::Context::default();
            let id = egui::Id::new("press-slider");
            let size = vec2(300.0, 100.0);
            let clip = Rect::from_min_size(pos2(0.0, 0.0), size);
            let frame = |events| {
                let mut event = SliderEvent::None;
                run_on(&ctx, size, clip, events, |ui| {
                    ui.add_enabled_ui(enabled, |ui| {
                        event =
                            thin_slider(ui, &Palette::dark(), id, "Volume", 0.2, 100.0, Some(0.05));
                    });
                });
                event
            };
            frame(Vec::new());
            let rect = ctx.read_response(id).unwrap().rect;
            let pos = pos2(rect.left() + rect.width() * 0.75, rect.center().y);
            let button = |pressed| egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: egui::Modifiers::NONE,
            };
            let pressed = frame(vec![egui::Event::PointerMoved(pos), button(true)]);
            if enabled {
                assert!(
                    matches!(pressed, SliderEvent::Dragging(v) if (v - 0.75).abs() < 0.001),
                    "the initial press must preview volume without any mouse movement"
                );
            } else {
                assert!(matches!(pressed, SliderEvent::None));
            }
            let released = frame(vec![button(false)]);
            if enabled {
                assert!(matches!(released, SliderEvent::Committed(v) if (v - 0.75).abs() < 0.001));
                assert!(ctx.data(|data| data.get_temp::<f32>(id)).is_none());
                // A quick click can arrive entirely within one frame.
                let clicked = frame(vec![button(true), button(false)]);
                assert!(matches!(clicked, SliderEvent::Committed(v) if (v - 0.75).abs() < 0.001));
            } else {
                assert!(matches!(released, SliderEvent::None));
            }
        }
    }

    #[test]
    fn the_volume_triangle_settles_on_tens_where_clicked_and_as_dragged() {
        // Up from 64 %: nothing until the pointer reaches 70 %, then tens.
        assert_eq!(triangle_value(0.64, 0.03, false), 0.64);
        assert!((triangle_value(0.64, 0.06, false) - 0.7).abs() < 1e-6);
        assert!((triangle_value(0.64, 0.2, false) - 0.8).abs() < 1e-6);
        // Down likewise, and never past either end.
        assert_eq!(triangle_value(0.64, -0.02, false), 0.64);
        assert!((triangle_value(0.64, -0.05, false) - 0.6).abs() < 1e-6);
        assert_eq!(triangle_value(0.64, -2.0, false), 0.0);
        assert_eq!(triangle_value(0.64, 2.0, false), 1.0);
        // Shift: any percent.
        assert!((triangle_value(0.64, 0.03, true) - 0.67).abs() < 1e-6);

        let ctx = egui::Context::default();
        let id = egui::Id::new("volume-triangle");
        let size = vec2(400.0, 100.0);
        let clip = Rect::from_min_size(pos2(0.0, 0.0), size);
        let snap = std::cell::Cell::new(true);
        let frame = |events| {
            let mut event = SliderEvent::None;
            run_on(&ctx, size, clip, events, |ui| {
                event = volume_triangle(
                    ui,
                    &Palette::dark(),
                    id,
                    "Volume",
                    0.4,
                    vec2(200.0, 28.0),
                    Some(0.05),
                    snap.get(),
                );
            });
            event
        };
        frame(Vec::new());
        let rect = ctx.read_response(id).unwrap().rect;
        let at = |fraction: f32| pos2(rect.left() + rect.width() * fraction, rect.center().y);
        let button = |pos, pressed, modifiers| egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers,
        };
        let none = egui::Modifiers::NONE;
        // A press changes nothing; the click it ends sets the volume where it
        // landed, to the nearest ten, or any percent without snapping.
        let pressed = frame(vec![
            egui::Event::PointerMoved(at(0.88)),
            button(at(0.88), true, none),
        ]);
        assert!(matches!(pressed, SliderEvent::None));
        let released = frame(vec![button(at(0.88), false, none)]);
        assert!(
            matches!(released, SliderEvent::Committed(v) if (v - 0.9).abs() < 1e-4),
            "a click sets the volume, snapped"
        );
        snap.set(false);
        let clicked = frame(vec![
            button(at(0.88), true, none),
            button(at(0.88), false, none),
        ]);
        assert!(
            matches!(clicked, SliderEvent::Committed(v) if (v - 0.88).abs() < 1e-4),
            "without snapping, any percent"
        );
        snap.set(true);
        // A drag a quarter along, from anywhere, takes 40 % to 60 %.
        frame(vec![
            egui::Event::PointerMoved(at(0.1)),
            button(at(0.1), true, none),
        ]);
        let dragged = frame(vec![egui::Event::PointerMoved(at(0.35))]);
        assert!(
            matches!(dragged, SliderEvent::Dragging(v) if (v - 0.6).abs() < 1e-4),
            "dragged to 60 %"
        );
        let committed = frame(vec![button(at(0.35), false, none)]);
        assert!(matches!(committed, SliderEvent::Committed(v) if (v - 0.6).abs() < 1e-4));
        // With Shift held, the same drag lands on 65 %.
        let shift = egui::Modifiers::SHIFT;
        frame(vec![
            egui::Event::ModifiersChanged(shift),
            egui::Event::PointerMoved(at(0.1)),
            button(at(0.1), true, shift),
        ]);
        let fine = frame(vec![egui::Event::PointerMoved(at(0.35))]);
        assert!(
            matches!(fine, SliderEvent::Dragging(v) if (v - 0.65).abs() < 1e-4),
            "Shift gives any percent"
        );
        frame(vec![button(at(0.35), false, shift)]);
    }

    fn run(size: Vec2, clip: Rect, events: Vec<egui::Event>, f: impl FnMut(&mut Ui)) {
        run_on(&egui::Context::default(), size, clip, events, f);
    }

    #[test]
    fn virtual_rows_only_build_visible_indices() {
        let mut painted = Vec::new();
        let size = vec2(400.0, 240.0);
        let clip = Rect::from_min_size(pos2(0.0, 0.0), size);
        run(size, clip, Vec::new(), |ui| {
            virtual_rows(ui, 10_000, 40.0, |_, index| painted.push(index));
        });
        assert!(
            painted.len() < 20,
            "a long list must not build every row: {} painted",
            painted.len()
        );
        assert!(!painted.is_empty());
        assert_eq!(painted[0], 0);
        assert!(
            painted.windows(2).all(|pair| pair[1] == pair[0] + 1),
            "visible indices must be consecutive"
        );
    }

    #[test]
    fn virtual_rows_keep_full_height_when_scrolled() {
        let mut painted = Vec::new();
        let mut span = 0.0;
        let size = vec2(400.0, 800.0);
        let clip = Rect::from_min_max(pos2(0.0, 400.0), pos2(400.0, 600.0));
        run(size, clip, Vec::new(), |ui| {
            let start = ui.cursor().top();
            virtual_rows(ui, 10_000, 40.0, |ui, index| {
                painted.push(index);
                ui.allocate_exact_size(vec2(ui.available_width(), 40.0), Sense::hover());
            });
            span = ui.cursor().top() - start;
        });
        assert!(
            (span - 10_000.0 * 40.0).abs() < 1.0,
            "scroll height must match the full list, got {span}"
        );
        assert!(
            painted.first().copied().unwrap_or(0) >= 8,
            "rows above the clip must be skipped: {painted:?}"
        );
        assert!(
            painted.last().copied().unwrap_or(0) < 20,
            "rows below the clip must be skipped: {painted:?}"
        );
        assert!(painted.len() < 20);
    }

    #[test]
    fn a_click_on_a_visible_virtual_row_still_fires() {
        let ctx = egui::Context::default();
        let size = vec2(400.0, 240.0);
        let clip = Rect::from_min_size(pos2(0.0, 0.0), size);
        let mut row0 = Rect::NOTHING;
        run_on(&ctx, size, clip, Vec::new(), |ui| {
            virtual_rows(ui, 500, 40.0, |ui, index| {
                let (rect, _) =
                    ui.allocate_exact_size(vec2(ui.available_width(), 40.0), Sense::click());
                if index == 0 {
                    row0 = rect;
                }
            });
        });
        let pos = row0.center();
        let mut clicked = None;
        let events = vec![
            egui::Event::PointerMoved(pos),
            egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed: true,
                modifiers: egui::Modifiers::NONE,
            },
            egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: egui::Modifiers::NONE,
            },
        ];
        run_on(&ctx, size, clip, events, |ui| {
            virtual_rows(ui, 500, 40.0, |ui, index| {
                let (_, response) =
                    ui.allocate_exact_size(vec2(ui.available_width(), 40.0), Sense::click());
                if response.clicked() {
                    clicked = Some(index);
                }
            });
        });
        assert_eq!(clicked, Some(0));
    }

    #[test]
    fn load_more_asks_when_the_list_end_is_near() {
        let mut app = test_app();
        let size = vec2(400.0, 800.0);
        let clip = Rect::from_min_size(pos2(0.0, 0.0), size);
        run(size, clip, Vec::new(), |ui| {
            virtual_rows(ui, 5, 40.0, |ui, _| {
                ui.allocate_exact_size(vec2(ui.available_width(), 40.0), Sense::hover());
            });
            load_more_when_near_end(ui, &mut app, Page::Albums, true);
        });
        assert!(
            app.actions
                .iter()
                .any(|action| matches!(action, Action::LoadMore(Page::Albums))),
            "a short list must request the next page: {:?}",
            app.actions
        );
    }

    #[test]
    fn load_more_waits_until_a_long_list_is_near_the_end() {
        let mut app = test_app();
        let size = vec2(400.0, 200.0);
        let clip = Rect::from_min_size(pos2(0.0, 0.0), size);
        run(size, clip, Vec::new(), |ui| {
            virtual_rows(ui, 10_000, 40.0, |_, _| {});
            load_more_when_near_end(ui, &mut app, Page::Albums, true);
        });
        assert!(
            app.actions.is_empty(),
            "the top of a long list must not page: {:?}",
            app.actions
        );

        run(
            size,
            Rect::from_min_max(pos2(0.0, 399_200.0), pos2(400.0, 400_000.0)),
            Vec::new(),
            |ui| {
                virtual_rows(ui, 10_000, 40.0, |_, _| {});
                load_more_when_near_end(ui, &mut app, Page::Albums, true);
            },
        );
        assert!(
            app.actions
                .iter()
                .any(|action| matches!(action, Action::LoadMore(Page::Albums))),
            "scrolling near the end must page: {:?}",
            app.actions
        );
    }

    #[test]
    fn virtual_rows_keep_the_gap_a_for_loop_would() {
        let size = vec2(400.0, 800.0);
        let clip = Rect::from_min_size(pos2(0.0, 0.0), size);
        let mut loop_span = 0.0;
        let mut virt_span = 0.0;
        run(size, clip, Vec::new(), |ui| {
            let start = ui.cursor().top();
            for _ in 0..8 {
                ui.allocate_exact_size(vec2(ui.available_width(), 40.0), Sense::hover());
            }
            loop_span = ui.cursor().top() - start;
        });
        run(size, clip, Vec::new(), |ui| {
            let start = ui.cursor().top();
            let gap = ui.spacing().item_spacing.y;
            virtual_rows(ui, 8, 40.0 + gap, |ui, _| {
                let width = ui.available_width();
                ui.allocate_exact_size(vec2(width, 40.0), Sense::hover());
                ui.allocate_space(vec2(width, gap));
            });
            virt_span = ui.cursor().top() - start;
        });
        assert!(
            loop_span > 8.0 * 40.0,
            "a for-loop keeps item spacing: {loop_span}"
        );
        assert!(
            (loop_span - virt_span).abs() < 1.0,
            "playing-next style virtual rows must keep that spacing: loop={loop_span} virtual={virt_span}"
        );
    }

    #[test]
    fn virtual_wrapped_cards_keep_widget_ids_when_the_first_row_changes() {
        use std::collections::HashMap;
        let ctx = egui::Context::default();
        let size = vec2(400.0, 800.0);
        let mut top_ids = HashMap::new();
        run_on(
            &ctx,
            size,
            Rect::from_min_size(pos2(0.0, 0.0), vec2(400.0, 220.0)),
            Vec::new(),
            |ui| {
                virtual_wrapped_cards(ui, 40, 180.0, |ui, index| {
                    let response = ui.button(format!("Card {index}"));
                    top_ids.insert(index, response.id);
                });
            },
        );
        let mut scrolled_ids = HashMap::new();
        run_on(
            &ctx,
            size,
            Rect::from_min_max(pos2(0.0, 400.0), pos2(400.0, 620.0)),
            Vec::new(),
            |ui| {
                virtual_wrapped_cards(ui, 40, 180.0, |ui, index| {
                    let response = ui.button(format!("Card {index}"));
                    scrolled_ids.insert(index, response.id);
                });
            },
        );
        let shared = top_ids
            .keys()
            .find(|index| scrolled_ids.contains_key(index))
            .copied()
            .expect("a card must remain built after the first visible row changes");
        assert_eq!(
            top_ids[&shared], scrolled_ids[&shared],
            "card {shared} must keep its widget id when earlier rows leave the clip"
        );
    }

    #[test]
    fn virtual_wrapped_cards_only_build_visible_rows() {
        let mut painted = Vec::new();
        let size = vec2(400.0, 220.0);
        let clip = Rect::from_min_size(pos2(0.0, 0.0), size);
        run(size, clip, Vec::new(), |ui| {
            virtual_wrapped_cards(ui, 200, 180.0, |_, index| painted.push(index));
        });
        assert!(
            painted.len() < 40,
            "a long grid must not build every card: {} painted",
            painted.len()
        );
        assert!(!painted.is_empty());
        assert_eq!(painted[0], 0);
    }

    fn song(uri: &str) -> PlayableItem {
        PlayableItem::Track(Track {
            uri: uri.to_string(),
            ..Default::default()
        })
    }

    /// Squeezed narrower than [`COVERS_ONLY_BELOW`], a row with a cover
    /// shows the cover alone; wider, its other columns come back.
    #[test]
    fn a_squeezed_row_shows_its_cover_alone() {
        let item = song("spotify:track:narrow");
        let context = RowContext::Queue;
        for compact in [false, true] {
            let row = TrackRow {
                index: 0,
                number: Some(1),
                item: &item,
                context: &context,
                show_cover: true,
                show_album: true,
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
            };
            let narrow = columns(COVERS_ONLY_BELOW - 1.0, &row);
            assert!(narrow.cover > 0.0);
            assert_eq!(
                narrow.number + narrow.heart + narrow.duration + narrow.more + narrow.album,
                0.0,
                "only the cover"
            );
            let wide = columns(COVERS_ONLY_BELOW + 200.0, &row);
            assert!(wide.duration > 0.0, "the duration comes back");
        }
    }

    #[test]
    fn track_row_selection_preserves_transparency_and_focus_without_an_outline() {
        for mut palette in [Palette::dark(), Palette::light()] {
            // A vivid custom accent must not tint a selected row either.
            palette.accent = Color32::from_rgb(255, 0, 90);
            for (picked, focused) in [(true, false), (true, true), (false, true)] {
                let mut app = test_app();
                app.backend.shutdown();
                app.palette = palette;
                let ctx = egui::Context::default();
                theme::install(&ctx);
                theme::apply(&ctx, &palette);
                let item = song("spotify:track:selected");
                let context = RowContext::Queue;
                let mut rect = Rect::NOTHING;
                let mut id = egui::Id::NULL;
                let mut draw = || {
                    let mut output = ctx.run_ui(
                        egui::RawInput {
                            screen_rect: Some(Rect::from_min_size(
                                egui::Pos2::ZERO,
                                vec2(760.0, 520.0),
                            )),
                            events: vec![egui::Event::PointerGone],
                            ..Default::default()
                        },
                        |ui| {
                            let (response, _) = track_row_response(
                                ui,
                                &mut app,
                                TrackRow {
                                    index: 0,
                                    number: Some(1),
                                    item: &item,
                                    context: &context,
                                    show_cover: false,
                                    show_album: false,
                                    added_at: None,
                                    added_by: None,
                                    show_added_by: false,
                                    show_plays: false,
                                    compact: false,
                                    thin: false,
                                    shift: 0.0,
                                    picked,
                                    picked_songs: &[],
                                    pickable: false,
                                    picked_positions: &[],
                                    position: None,
                                    sync: None,
                                    repeats: &[],
                                },
                            );
                            rect = response.rect;
                            id = response.id;
                            if focused {
                                response.request_focus();
                            }
                        },
                    );
                    output.textures_delta.clear();
                    output
                };
                draw();
                let output = draw();
                let fills: Vec<_> = output
                    .shapes
                    .iter()
                    .filter_map(|shape| match &shape.shape {
                        egui::epaint::Shape::Rect(shape) if shape.rect == rect => Some(shape.fill),
                        _ => None,
                    })
                    .collect();
                assert_eq!(
                    fills,
                    [if picked {
                        palette
                            .secondary
                            .gamma_multiply(if focused { 0.30 } else { 0.20 })
                    } else {
                        palette
                            .surface_hover
                            .gamma_multiply(if palette.dark { 0.7 } else { 1.0 })
                    }]
                );
                if focused {
                    assert!(ctx.memory(|memory| memory.has_focus(id)));
                }
                assert!(
                    output.shapes.iter().all(|shape| match &shape.shape {
                        egui::epaint::Shape::Rect(shape)
                            if shape.rect == rect || shape.rect == rect.expand(2.0) =>
                        {
                            shape.stroke == Stroke::NONE
                                && (shape.rect != rect
                                    || shape.corner_radius == CornerRadius::same(6))
                        }
                        _ => true,
                    }),
                    "row selection and focus must not add a border or change the row shape"
                );
                assert_eq!(rect.height(), theme::ROW_HEIGHT);
                assert!(app.actions.is_empty());
            }
        }
    }

    #[test]
    fn dragging_a_picked_row_carries_the_whole_selection() {
        let first = song("spotify:track:first");
        let second = song("spotify:track:second");
        let dragged = dragged_items(&second, true, &[first.clone(), second.clone()]);
        assert_eq!(
            dragged.iter().map(PlayableItem::uri).collect::<Vec<_>>(),
            [first.uri(), second.uri()],
            "the sidebar receives every selected row in table order"
        );
    }

    #[test]
    fn dragging_multiple_songs_labels_the_first_and_the_rest() {
        let track = DragTrack {
            title: "Fitraten (VDJ Fly LoFi)".into(),
            image: None,
            items: vec![
                PlayableItem::Track(Track {
                    name: "Kora Panna".into(),
                    ..Default::default()
                }),
                PlayableItem::Track(Track {
                    name: "Fitraten (VDJ Fly LoFi)".into(),
                    ..Default::default()
                }),
            ],
            from: None,
            source_playlist: None,
        };
        assert_eq!(drag_label(Locale::English, &track), "Kora Panna + 1 more");
    }

    #[test]
    fn menu_submenu_registers_focus_and_opens_from_keyboard() {
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);
        let palette = Palette::dark();
        let mut child_rendered = false;
        let mut target_id = None;

        // Frame 1: secondary click to open context menu
        let input1 = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(400.0, 400.0))),
            events: vec![egui::Event::PointerButton {
                pos: pos2(50.0, 50.0),
                button: egui::PointerButton::Secondary,
                pressed: true,
                modifiers: egui::Modifiers::NONE,
            }],
            ..Default::default()
        };
        let mut output1 = ctx.run_ui(input1, |ui| {
            let res = ui.allocate_response(vec2(100.0, 100.0), Sense::click());
            egui::Popup::menu(&res).open(true).show(|ui| {
                let prev_id = ui.next_auto_id();
                target_id = Some(prev_id);
                menu_submenu(ui, &palette, None, "Submenu", |ui| {
                    child_rendered = true;
                    ui.label("Child content");
                });
            });
        });
        output1.textures_delta.clear();

        let target_id = target_id.expect("context menu must be opened and render submenu button");
        assert!(!child_rendered, "submenu child must be closed initially");

        // Request keyboard focus onto the submenu button
        ctx.memory_mut(|mem| mem.request_focus(target_id));

        // Frame 2: trigger activation via Space key
        let input2 = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(400.0, 400.0))),
            events: vec![egui::Event::Key {
                key: egui::Key::Space,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            }],
            ..Default::default()
        };
        let mut output2 = ctx.run_ui(input2, |ui| {
            let res = ui.allocate_response(vec2(100.0, 100.0), Sense::click());
            egui::Popup::menu(&res).open(true).show(|ui| {
                menu_submenu(ui, &palette, None, "Submenu", |ui| {
                    child_rendered = true;
                    ui.label("Child content");
                });
            });
        });
        output2.textures_delta.clear();

        assert!(
            child_rendered,
            "menu_submenu must open child contents when Space is pressed while focused"
        );

        // Frame 3: toggle closed with Space, then reopen with Enter
        let input3 = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(400.0, 400.0))),
            events: vec![egui::Event::Key {
                key: egui::Key::Space,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            }],
            ..Default::default()
        };
        child_rendered = false;
        let mut output3 = ctx.run_ui(input3, |ui| {
            let res = ui.allocate_response(vec2(100.0, 100.0), Sense::click());
            egui::Popup::menu(&res).open(true).show(|ui| {
                menu_submenu(ui, &palette, None, "Submenu", |ui| {
                    child_rendered = true;
                    ui.label("Child content");
                });
            });
        });
        output3.textures_delta.clear();
        assert!(
            !child_rendered,
            "menu_submenu must close child contents when Space is pressed again"
        );

        // Frame 4: reopen with Enter
        let input4 = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(400.0, 400.0))),
            events: vec![egui::Event::Key {
                key: egui::Key::Enter,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            }],
            ..Default::default()
        };
        child_rendered = false;
        let mut output4 = ctx.run_ui(input4, |ui| {
            let res = ui.allocate_response(vec2(100.0, 100.0), Sense::click());
            egui::Popup::menu(&res).open(true).show(|ui| {
                menu_submenu(ui, &palette, None, "Submenu", |ui| {
                    child_rendered = true;
                    ui.label("Child content");
                });
            });
        });
        output4.textures_delta.clear();
        assert!(
            child_rendered,
            "menu_submenu must open child contents when Enter is pressed while focused"
        );
    }

    /// Draws a settings row in a window `width` points wide with a control
    /// `control_width` points wide; returns the description's and the
    /// control's bounds.
    fn setting_row_bounds(
        width: f32,
        control_width: f32,
    ) -> (egui::accesskit::Rect, egui::accesskit::Rect) {
        let ctx = egui::Context::default();
        ctx.enable_accesskit();
        crate::theme::install(&ctx);
        let palette = crate::theme::Palette::dark();
        // Long enough to wrap, as a translation of a short English line can be.
        let description = "Höhere Bitraten verbrauchen mehr Daten und Cache-Speicher, \
            besonders unterwegs, und brauchen länger, bis die Wiedergabe beginnt, wenn die \
            Verbindung langsam ist.";
        let mut output = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(width, 600.0),
                )),
                ..Default::default()
            },
            |ui| {
                super::setting_row_sized(
                    ui,
                    &palette,
                    "Audioqualität",
                    description,
                    control_width,
                    |ui| {
                        let _ = ui.add_sized(
                            [control_width.max(40.0), 28.0],
                            egui::Button::new("The control"),
                        );
                    },
                );
            },
        );
        output.textures_delta.clear();
        let tree = output.platform_output.accesskit_update.unwrap();
        let bounds = |label: &str| {
            tree.nodes
                .iter()
                .find(|(_, node)| {
                    [node.label(), node.value()]
                        .into_iter()
                        .flatten()
                        .any(|text| text.starts_with(label))
                })
                .and_then(|(_, node)| node.bounds())
                .unwrap_or_else(|| panic!("{label} is drawn"))
        };
        (bounds("Höhere Bitraten"), bounds("The control"))
    }

    /// A settings row whose control is wider than the usual 260 points,
    /// like the audio quality choices, wraps its description before the
    /// control instead of running underneath it.
    #[test]
    fn a_setting_row_wraps_its_description_before_a_wide_control() {
        let (text, control) = setting_row_bounds(1000.0, 600.0);
        assert!(
            text.x1 <= control.x0,
            "the description ends at {} but the control starts at {}",
            text.x1,
            control.x0
        );
    }

    /// #574: in a narrow window a wide control leaves no room beside it,
    /// so it goes below the text rather than squeezing the text into a
    /// column one letter wide.
    #[test]
    fn a_setting_row_puts_a_control_that_leaves_no_room_below_its_text() {
        let (text, control) = setting_row_bounds(560.0, 600.0);
        assert!(
            text.width() >= super::SETTING_TEXT_MIN_WIDTH as f64,
            "the description is only {} points wide",
            text.width()
        );
        assert!(
            control.y0 >= text.y1,
            "the control starts at {} but the description ends at {}",
            control.y0,
            text.y1
        );
    }

    /// Ordinary controls stay beside the text while it has room, as they
    /// always did; only a window too narrow for both moves them below.
    #[test]
    fn an_ordinary_setting_row_keeps_its_control_beside_the_text() {
        let (below, beside) = setting_row_bounds(380.0, 0.0);
        assert!(
            beside.y0 >= below.y1,
            "a window too narrow for both puts the control below: {below:?} {beside:?}"
        );
        let (text, control) = setting_row_bounds(460.0, 0.0);
        // Stacked, the description would run under the control's column.
        assert!(
            text.x1 <= control.x0,
            "the control moved: description {text:?}, control {control:?}"
        );
    }

    /// Covers are painted well below their pixel size, so they are sampled
    /// through mipmaps: without them a 640 pixel cover on a 148 point card
    /// shows stair-stepped edges and grain.
    #[test]
    fn covers_are_uploaded_with_mipmaps() {
        let ctx = egui::Context::default();
        egui_extras::install_image_loaders(&ctx);
        let mut encoded = std::io::Cursor::new(Vec::new());
        image::RgbImage::from_pixel(64, 64, image::Rgb([20, 30, 40]))
            .write_to(&mut encoded, image::ImageFormat::Png)
            .unwrap();
        let uri = "bytes://mipmapped-cover.png";
        ctx.include_bytes(uri, encoded.into_inner());
        let palette = theme::Palette::dark();
        let started = std::time::Instant::now();
        while !ctx
            .tex_manager()
            .read()
            .allocated()
            .any(|(_, meta)| meta.name == uri)
        {
            assert!(
                started.elapsed() < std::time::Duration::from_secs(10),
                "the cover never loaded"
            );
            let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
                let rect = Rect::from_min_size(pos2(0.0, 0.0), vec2(148.0, 148.0));
                paint_cover(ui, &palette, Some(uri), rect, 6.0, Icon::Disc, None);
            });
            output.textures_delta.clear();
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
        let manager = ctx.tex_manager();
        let manager = manager.read();
        let (_, meta) = manager
            .allocated()
            .find(|(_, meta)| meta.name == uri)
            .unwrap();
        assert_eq!(meta.options, crate::images::COVER_TEXTURE);
        assert_eq!(meta.options.mipmap_mode, Some(egui::TextureFilter::Linear));
    }
}
